use std::{
    io::{Read, Write},
    path::Path,
};

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use native_tls::TlsConnector;
use postgres_native_tls::MakeTlsConnector;
use rusqlite::{backup::Backup, Connection};

use crate::db::{now_iso, open_sqlite_conn, AppContext};

async fn connect_pg(dsn_raw: &str) -> Result<tokio_postgres::Client, String> {
    let dsn = if let Some(rest) = dsn_raw.strip_prefix("postgres://") {
        format!("postgresql://{}", rest)
    } else {
        dsn_raw.to_string()
    };

    let tls_builder = TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| format!("TLS build failed: {}", e))?;
    let tls = MakeTlsConnector::new(tls_builder);

    let (client, connection) = tokio_postgres::connect(&dsn, tls)
        .await
        .map_err(|e| format!("PG connect failed: {}", e))?;

    tokio::spawn(async move {
        if let Err(e) = connection.await {
            eprintln!("[WARN] PG connection task ended: {}", e);
        }
    });

    Ok(client)
}

pub async fn restore_db_from_cloud(db_path: &Path, pg_url: Option<&str>) {
    let Some(dsn) = pg_url.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };

    let client = match connect_pg(dsn).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[WARN] Cloud DB restore skipped: {}", e);
            return;
        }
    };

    if let Err(e) = client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS tc_db_snapshots (
                id INTEGER PRIMARY KEY,
                compressed_db BYTEA NOT NULL,
                updated_at TEXT NOT NULL
            );",
        )
        .await
    {
        eprintln!("[WARN] Cloud DB table init skipped: {}", e);
        return;
    }

    match client
        .query_opt("SELECT compressed_db FROM tc_db_snapshots WHERE id = 1", &[])
        .await
    {
        Ok(Some(row)) => {
            let compressed: Vec<u8> = row.get(0);
            let mut decoder = ZlibDecoder::new(&compressed[..]);
            let mut raw = Vec::new();
            if let Err(e) = decoder.read_to_end(&mut raw) {
                eprintln!("[WARN] Cloud DB decompress failed: {}", e);
                return;
            }
            if raw.len() >= 100 && raw.starts_with(b"SQLite format 3\0") {
                let tmp_path = db_path.with_extension("db.cloud_tmp");
                if let Err(e) = std::fs::write(&tmp_path, &raw) {
                    eprintln!("[WARN] Cloud DB temp write failed: {}", e);
                    return;
                }
                let ok_users = open_sqlite_conn(&tmp_path)
                    .and_then(|c| c.query_row("SELECT COUNT(*) FROM users", [], |r| r.get::<_, i64>(0)).map_err(Into::into))
                    .unwrap_or(0);
                if ok_users > 0 {
                    for suf in ["-wal", "-shm"] {
                        let aux = format!("{}{}", db_path.display(), suf);
                        let _ = std::fs::remove_file(aux);
                    }
                    if let Err(e) = std::fs::rename(&tmp_path, db_path) {
                        eprintln!("[WARN] Cloud DB rename failed: {}", e);
                    } else {
                        println!("Cloud DB snapshot restored successfully ({} users).", ok_users);
                    }
                } else {
                    let _ = std::fs::remove_file(&tmp_path);
                }
            }
        }
        Ok(None) => {
            // No cloud snapshot yet: seed initial snapshot
            let _ = push_snapshot(db_path, dsn).await;
        }
        Err(e) => {
            eprintln!("[WARN] Cloud DB fetch failed: {}", e);
        }
    }
}

pub async fn push_snapshot(db_path: &Path, dsn: &str) -> Result<(), String> {
    if !db_path.exists() {
        return Ok(());
    }
    let db_path_owned = db_path.to_path_buf();
    let payload = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let tmp_path = std::env::temp_dir().join(format!("tc_snap_{}.db", uuid::Uuid::new_v4()));
        {
            let src = Connection::open(&db_path_owned).map_err(|e| e.to_string())?;
            let mut dst = Connection::open(&tmp_path).map_err(|e| e.to_string())?;
            let backup = Backup::new(&src, &mut dst).map_err(|e| e.to_string())?;
            backup.run_to_completion(100, std::time::Duration::from_millis(10), None).map_err(|e| e.to_string())?;
        }
        let raw = std::fs::read(&tmp_path).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&tmp_path);
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&raw).map_err(|e| e.to_string())?;
        encoder.finish().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    let client = connect_pg(dsn).await?;
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS tc_db_snapshots (
                id INTEGER PRIMARY KEY,
                compressed_db BYTEA NOT NULL,
                updated_at TEXT NOT NULL
            );",
        )
        .await
        .map_err(|e| e.to_string())?;

    let now = now_iso();
    client
        .execute(
            "INSERT INTO tc_db_snapshots (id, compressed_db, updated_at)
             VALUES (1, $1, $2)
             ON CONFLICT (id) DO UPDATE SET
                 compressed_db = EXCLUDED.compressed_db,
                 updated_at = EXCLUDED.updated_at",
            &[&payload, &now],
        )
        .await
        .map_err(|e| e.to_string())?;

    Ok(())
}

pub fn spawn_cloud_sync_worker(ctx: AppContext) {
    let Some(dsn) = ctx.pg_url.clone().filter(|s| !s.trim().is_empty()) else {
        return;
    };
    tokio::spawn(async move {
        loop {
            ctx.pg_notify.notified().await;
            // Small coalesce delay for rapid sequences
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            let _guard = ctx.pg_sync_lock.lock().await;
            if let Err(e) = push_snapshot(&ctx.db_path, &dsn).await {
                eprintln!("[WARN] Cloud DB sync failed: {}", e);
            }
        }
    });
}
