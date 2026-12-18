use std::{path::PathBuf, sync::Arc};

use tech_control_server::{
    build_router,
    db::{init_migrations, AppContext},
    pg_sync::{restore_db_from_cloud, spawn_cloud_sync_worker},
};
use tokio::sync::{Mutex, Notify};

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8000);

    let db_path = std::env::var("TC_DB_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/tech_control.db"));
    let uploads_dir = std::env::var("TC_UPLOADS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("uploads"));
    let static_dir = std::env::var("TC_STATIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("static"));
    let dist_dir = std::env::var("TC_DIST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("dist"));
    let apk_path = std::env::var("TC_APK_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("TechControl.apk"));
    let pg_url = std::env::var("DATABASE_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let _ = std::fs::create_dir_all("data");
    let _ = std::fs::create_dir_all(&uploads_dir);
    let _ = std::fs::create_dir_all(&static_dir);
    let _ = std::fs::create_dir_all(&dist_dir);

    restore_db_from_cloud(&db_path, pg_url.as_deref()).await;
    init_migrations(&db_path).expect("Failed to initialize SQLite migrations");

    let ctx = AppContext {
        db_path,
        uploads_dir,
        static_dir,
        dist_dir,
        apk_path,
        db_lock: Arc::new(Mutex::new(())),
        pg_url,
        pg_sync_lock: Arc::new(Mutex::new(())),
        pg_notify: Arc::new(Notify::new()),
    };

    spawn_cloud_sync_worker(ctx.clone());

    let app = build_router(ctx);
    let addr = format!("0.0.0.0:{}", port);
    println!("Tech Control Rust backend starting on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind TCP listener");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("Server failed");
}
