use std::{
    io::{Read, Write},
    path::Path,
    sync::Arc,
};

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use rusqlite::{backup::Backup, Connection};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as TlsError, SignatureScheme};
use tokio_postgres::NoTls;
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::db::{now_iso, open_sqlite_conn, AppContext};

#[derive(Debug)]
struct AcceptAnyCertVerifier;

impl ServerCertVerifier for AcceptAnyCertVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

async fn connect_pg(dsn_raw: &str) -> Result<tokio_postgres::Client, String> {
    let dsn = if let Some(rest) = dsn_raw.strip_prefix("postgres://") {
        format!("postgresql://{}", rest)
    } else {
        dsn_raw.to_string()
    };

    if dsn.contains("sslmode=disable") {
        let (client, connection) = tokio_postgres::connect(&dsn, NoTls)
            .await
            .map_err(|e| format!("PG NoTls connect failed: {}", e))?;
        tokio::spawn(async move {
            if let Err(e) = connection.await {
                eprintln!("[WARN] PG connection task ended: {}", e);
            }
        });
        return Ok(client);
    }

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls_cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS versions err: {}", e))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AcceptAnyCertVerifier))
        .with_no_client_auth();
    let tls = MakeRustlsConnect::new(tls_cfg);

    match tokio_postgres::connect(&dsn, tls).await {
        Ok((client, connection)) => {
            tokio::spawn(async move {
                if let Err(e) = connection.await {
                    eprintln!("[WARN] PG TLS connection task ended: {}", e);
                }
            });
            Ok(client)
        }
        Err(_tls_err) => {
            // Fallback to NoTls for Render internal VPC Postgres sockets without SSL enabled
            let clean_dsn = dsn
                .replace("?sslmode=prefer", "")
                .replace("&sslmode=prefer", "");
            let (client, connection) = tokio_postgres::connect(&clean_dsn, NoTls)
                .await
                .map_err(|e| format!("PG connect failed: {}", e))?;
            tokio::spawn(async move {
                if let Err(e) = connection.await {
                    eprintln!("[WARN] PG NoTls fallback connection ended: {}", e);
                }
            });
            Ok(client)
        }
    }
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
                    .and_then(|c| {
                        c.query_row("SELECT COUNT(*) FROM users", [], |r| r.get::<_, i64>(0))
                            .map_err(Into::into)
                    })
                    .unwrap_or(0);
                if ok_users > 0 {
                    for suf in ["-wal", "-shm"] {
                        let aux = format!("{}{}", db_path.display(), suf);
                        let _ = std::fs::remove_file(aux);
                    }
                    if let Err(e) = std::fs::rename(&tmp_path, db_path) {
                        eprintln!("[WARN] Cloud DB rename failed: {}", e);
                    } else {
                        println!(
                            "Cloud DB snapshot restored successfully ({} users).",
                            ok_users
                        );
                    }
                } else {
                    let _ = std::fs::remove_file(&tmp_path);
                }
            }
        }
        Ok(None) => {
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
            backup
                .run_to_completion(100, std::time::Duration::from_millis(10), None)
                .map_err(|e| e.to_string())?;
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
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            let _guard = ctx.pg_sync_lock.lock().await;
            if let Err(e) = push_snapshot(&ctx.db_path, &dsn).await {
                eprintln!("[WARN] Cloud DB sync failed: {}", e);
            }
        }
    });
}
