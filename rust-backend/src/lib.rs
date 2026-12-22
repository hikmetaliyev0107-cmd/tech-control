pub mod auth;
pub mod db;
pub mod error;
pub mod handlers;
pub mod pg_sync;

use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderName, HeaderValue, Method, Request},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
    Router,
};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};

use crate::db::AppContext;
use crate::handlers::{auth as h_auth, inventory as h_inv, media_backup_chat as h_mbc};

async fn no_cache_middleware(req: Request<axum::body::Body>, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let mut res = next.run(req).await;
    res.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if path.starts_with("/api/") && path != "/api/backup" {
        let h = res.headers_mut();
        h.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store, no-cache, must-revalidate"),
        );
        h.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
        h.insert(header::EXPIRES, HeaderValue::from_static("0"));
    } else if path == "/"
        || (path.starts_with("/static/") && (path.ends_with(".css") || path.ends_with(".js")))
    {
        res.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-cache, no-store, must-revalidate"),
        );
    }
    res
}

pub fn build_router(ctx: AppContext) -> Router {
    let static_service = ServeDir::new(&ctx.static_dir);
    let uploads_service = ServeDir::new(&ctx.uploads_dir);
    let dist_index = ctx.dist_dir.join("index.html");
    let dist_service = ServeDir::new(&ctx.dist_dir).not_found_service(ServeFile::new(dist_index));

    Router::new()
        .route("/health", get(h_mbc::health_check))
        .route("/download", get(h_mbc::download_page))
        .route("/sw.js", get(h_mbc::serve_sw))
        .route("/api/apk/techcontrol.apk", get(h_mbc::get_apk_file))
        // Auth
        .route("/api/auth/users", get(h_auth::auth_users))
        .route("/api/auth/login", post(h_auth::auth_login))
        .route("/api/auth/me", get(h_auth::auth_me))
        .route("/api/auth/change-password", post(h_auth::auth_change_password))
        .route(
            "/api/auth/admin-reset-password",
            post(h_auth::auth_admin_reset_password),
        )
        .route("/api/auth/logout", post(h_auth::auth_logout))
        .route("/api/users/update", post(h_auth::update_users))
        // State & Inventory Actions
        .route("/api/state", get(h_inv::get_state))
        .route("/api/action/checkout", post(h_inv::action_checkout))
        .route("/api/action/handover", post(h_inv::action_handover))
        .route("/api/action/return", post(h_inv::action_return))
        .route("/api/action/bulk-checkout", post(h_inv::action_bulk_checkout))
        .route("/api/action/bulk-return", post(h_inv::action_bulk_return))
        .route("/api/action/bulk-handover", post(h_inv::action_bulk_handover))
        .route("/api/action/kit/checkout", post(h_inv::action_kit_checkout))
        .route("/api/action/kit/return", post(h_inv::action_kit_return))
        .route("/api/action/report-damage", post(h_inv::report_damage))
        .route("/api/action/resolve-damage", post(h_inv::action_resolve_damage))
        .route(
            "/api/damages/delete/{damage_id}",
            post(h_inv::delete_damage_record),
        )
        .route(
            "/api/damages/clear-resolved",
            post(h_inv::clear_resolved_damages),
        )
        // Kits & Items & History
        .route("/api/kits/create", post(h_inv::admin_create_kit))
        .route("/api/kits/{kit_id}/add-items", post(h_inv::kit_add_items))
        .route("/api/kits/{kit_id}/remove-item", post(h_inv::kit_remove_item))
        .route("/api/kits/delete/{kit_id}", post(h_inv::admin_delete_kit))
        .route("/api/items/create", post(h_inv::admin_create_items))
        .route("/api/items/status", post(h_inv::admin_update_item_status))
        .route(
            "/api/items/delete/{item_code}",
            post(h_inv::admin_delete_item),
        )
        .route(
            "/api/admin/item-history/{item_code}",
            get(h_inv::admin_get_item_history),
        )
        .route(
            "/api/history/delete/{history_id}",
            post(h_inv::admin_delete_history_entry),
        )
        .route(
            "/api/history/clear-damage-logs",
            post(h_inv::admin_clear_damage_history_logs),
        )
        // Media, Backup, Chat
        .route("/api/upload-photo", post(h_mbc::upload_photo))
        .route("/api/upload-media", post(h_mbc::upload_chat_media))
        .route("/api/backup", get(h_mbc::export_backup))
        .route("/api/backup/restore", post(h_mbc::import_backup))
        .route("/api/chat", get(h_mbc::get_chat_messages))
        .route("/api/chat/send", post(h_mbc::send_chat_message))
        .route(
            "/api/chat/delete/{msg_id}",
            post(h_mbc::delete_chat_message),
        )
        // Static assets & compiled WASM frontend
        .nest_service("/static", static_service)
        .nest_service("/uploads", uploads_service)
        .fallback_service(dist_service)
        .layer(DefaultBodyLimit::max(40 * 1024 * 1024))
        .layer(
            CorsLayer::new()
                .allow_origin([
                    HeaderValue::from_static("https://tech-control.onrender.com"),
                    HeaderValue::from_static("https://localhost"),
                    HeaderValue::from_static("capacitor://localhost"),
                ])
                .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
                .allow_headers([
                    header::CONTENT_TYPE,
                    header::AUTHORIZATION,
                    HeaderName::from_static("x-auth-token"),
                ]),
        )
        .layer(middleware::from_fn(no_cache_middleware))
        .with_state(ctx)
}
