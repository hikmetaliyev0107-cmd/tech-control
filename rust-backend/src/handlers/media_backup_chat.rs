use std::collections::HashMap;

use axum::{
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use rusqlite::{backup::Backup, params, Connection, OptionalExtension, Row};
use serde::Deserialize;
use serde_json::json;
use tech_control_shared::{
    ApiOk, ChatChannelMetaDto, ChatListResponse, ChatMessageDto, SendChatReq, SendChatResponse,
    UploadMediaResponse, UploadPhotoResponse, APP_VERSION,
};

use crate::{
    auth::{extract_token, require_admin, require_auth, resolve_session_user},
    db::{checkpoint_wal, init_migrations, now_iso, open_sqlite_conn, AppContext},
    error::ApiError,
    pg_sync::push_snapshot,
};

pub async fn health_check(State(ctx): State<AppContext>) -> impl IntoResponse {
    let cloud = ctx
        .pg_url
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    Json(json!({
        "status": "ok",
        "app": "Tech Control",
        "app_version": APP_VERSION,
        "runtime": "rust",
        "cloud_persistence": cloud
    }))
}

pub async fn serve_sw(State(ctx): State<AppContext>) -> Result<Response, ApiError> {
    let bytes = tokio::fs::read(ctx.static_dir.join("sw.js"))
        .await
        .map_err(|_| ApiError::NotFound("sw.js tapılmadı".to_string()))?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/javascript; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache, no-store, must-revalidate")
        .header("Service-Worker-Allowed", "/")
        .body(Body::from(bytes))
        .map_err(ApiError::db)
}

pub async fn download_page(State(ctx): State<AppContext>) -> Result<Response, ApiError> {
    let bytes = tokio::fs::read(ctx.static_dir.join("download.html"))
        .await
        .map_err(|_| ApiError::NotFound("download.html tapılmadı".to_string()))?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache, no-store, must-revalidate")
        .body(Body::from(bytes))
        .map_err(ApiError::db)
}

pub async fn get_apk_file(State(ctx): State<AppContext>) -> Result<Response, ApiError> {
    if !ctx.apk_path.exists() {
        return Err(ApiError::NotFound(
            "APK faylı hazırda generasiya olunur".to_string(),
        ));
    }
    let bytes = tokio::fs::read(&ctx.apk_path)
        .await
        .map_err(ApiError::db)?;
    let disp = format!("attachment; filename=\"TechControl-v{}.apk\"", APP_VERSION);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/vnd.android.package-archive")
        .header(header::CONTENT_DISPOSITION, disp)
        .header(header::CACHE_CONTROL, "no-cache, no-store, must-revalidate")
        .body(Body::from(bytes))
        .map_err(ApiError::db)
}

pub async fn upload_photo(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<UploadPhotoResponse>, ApiError> {
    let token = extract_token(&headers);
    let ctx_clone = ctx.clone();
    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let conn = ctx_clone.open_conn()?;
        if resolve_session_user(&conn, token.as_deref())?.is_none() {
            return Err(ApiError::Unauthorized(
                "Sessiya tapılmadı — zəhmət olmasa şifrə ilə daxil olun".to_string(),
            ));
        }
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    let mut uploaded: Option<(String, Vec<u8>)> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" || name == "photo" {
            let orig = field.file_name().unwrap_or("").to_string();
            let data = field
                .bytes()
                .await
                .map_err(|e| ApiError::BadRequest(e.to_string()))?
                .to_vec();
            if data.len() > 15 * 1024 * 1024 {
                return Err(ApiError::PayloadTooLarge(
                    "Şəkil 15 MB-dan böyük ola bilməz".to_string(),
                ));
            }
            uploaded = Some((orig, data));
            break;
        }
    }

    let (orig, bytes) =
        uploaded.ok_or_else(|| ApiError::BadRequest("Şəkil faylı seçilməyib".to_string()))?;
    let ext = std::path::Path::new(&orig)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e.to_ascii_lowercase()))
        .filter(|e| [".jpg", ".jpeg", ".png", ".webp", ".gif", ".heic"].contains(&e.as_str()))
        .unwrap_or_else(|| ".jpg".to_string());

    let unique_fn = format!(
        "photo_{}{}",
        &uuid::Uuid::new_v4().simple().to_string()[..10],
        ext
    );
    let dest = ctx.uploads_dir.join(&unique_fn);
    tokio::fs::write(&dest, bytes)
        .await
        .map_err(ApiError::db)?;

    Ok(Json(UploadPhotoResponse {
        url: format!("/uploads/{}", unique_fn),
    }))
}

pub async fn upload_chat_media(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<UploadMediaResponse>, ApiError> {
    let token = extract_token(&headers);
    let ctx_clone = ctx.clone();
    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let conn = ctx_clone.open_conn()?;
        if resolve_session_user(&conn, token.as_deref())?.is_none() {
            return Err(ApiError::Unauthorized(
                "Sessiya tapılmadı — zəhmət olmasa şifrə ilə daxil olun".to_string(),
            ));
        }
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    let mut kind_hint: Option<String> = None;
    let mut file_info: Option<(String, String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "kind_hint" {
            let txt = field
                .text()
                .await
                .map_err(|e| ApiError::BadRequest(e.to_string()))?;
            kind_hint = Some(txt);
        } else if name == "file" {
            let orig = std::path::Path::new(field.file_name().unwrap_or("fayl"))
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("fayl")
                .to_string();
            let ctype = field.content_type().unwrap_or("").to_ascii_lowercase();
            let data = field
                .bytes()
                .await
                .map_err(|e| ApiError::BadRequest(e.to_string()))?
                .to_vec();
            file_info = Some((orig, ctype, data));
        }
    }

    let (orig_name, content_type, data) =
        file_info.ok_or_else(|| ApiError::BadRequest("Fayl seçilməyib".to_string()))?;

    let mut ext = std::path::Path::new(&orig_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e.to_ascii_lowercase()))
        .unwrap_or_default();

    let blocked = [
        ".exe", ".bat", ".cmd", ".ps1", ".vbs", ".sh", ".msi", ".dll", ".html", ".htm", ".svg",
        ".js", ".mjs", ".php", ".py",
    ];
    if blocked.contains(&ext.as_str()) {
        return Err(ApiError::BadRequest(
            "Bu fayl növünə təhlükəsizlik səbəbilə icazə verilmir".to_string(),
        ));
    }

    let image_exts = [".jpg", ".jpeg", ".png", ".webp", ".gif", ".heic"];
    let voice_exts = [".webm", ".ogg", ".oga", ".mp3", ".m4a", ".wav", ".aac", ".opus"];
    let video_exts = [".mp4", ".mov", ".m4v", ".mkv", ".avi"];

    let media_type = match kind_hint.as_deref() {
        Some(h @ ("voice" | "video" | "image" | "file")) => h.to_string(),
        _ if image_exts.contains(&ext.as_str()) || content_type.starts_with("image/") => {
            "image".to_string()
        }
        _ if video_exts.contains(&ext.as_str()) || content_type.starts_with("video/") => {
            "video".to_string()
        }
        _ if voice_exts.contains(&ext.as_str()) || content_type.starts_with("audio/") => {
            "voice".to_string()
        }
        _ => "file".to_string(),
    };

    if ext.is_empty() {
        ext = match media_type.as_str() {
            "image" => ".jpg",
            "voice" => ".webm",
            "video" => ".mp4",
            _ => ".bin",
        }
        .to_string();
    }

    if data.len() > 35 * 1024 * 1024 {
        return Err(ApiError::PayloadTooLarge(
            "Fayl ölçüsü 35 MB-dan böyük ola bilməz".to_string(),
        ));
    }

    let file_size = data.len();
    let unique_fn = format!(
        "chat_{}_{}{}",
        media_type,
        &uuid::Uuid::new_v4().simple().to_string()[..10],
        ext
    );
    let dest = ctx.uploads_dir.join(&unique_fn);
    tokio::fs::write(&dest, data)
        .await
        .map_err(ApiError::db)?;

    Ok(Json(UploadMediaResponse {
        success: true,
        url: format!("/uploads/{}", unique_fn),
        media_type,
        file_name: orig_name,
        file_size,
    }))
}

#[derive(Deserialize)]
pub struct BackupQuery {
    #[serde(default)]
    pub token: Option<String>,
}

pub async fn export_backup(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Query(q): Query<BackupQuery>,
) -> Result<Response, ApiError> {
    let tok = extract_token(&headers).or(q.token);
    let ctx_clone = ctx.clone();

    let raw = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, ApiError> {
        let conn = ctx_clone.open_conn()?;
        let user = resolve_session_user(&conn, tok.as_deref())?;
        let is_admin = user.map(|u| u.role == "ADMIN").unwrap_or(false);
        if !is_admin {
            return Err(ApiError::Forbidden(
                "Baza nüsxəsini yalnız Admin yükləyə bilər".to_string(),
            ));
        }
        if !ctx_clone.db_path.exists() {
            return Err(ApiError::NotFound("Baza tapılmadı".to_string()));
        }
        let tmp_path = std::env::temp_dir().join(format!("tc_export_{}.db", uuid::Uuid::new_v4()));
        {
            let src = ctx_clone.open_conn()?;
            let mut dst = Connection::open(&tmp_path)?;
            let backup = Backup::new(&src, &mut dst)?;
            backup.run_to_completion(100, std::time::Duration::from_millis(5), None)?;
        }
        let bytes = std::fs::read(&tmp_path).map_err(ApiError::db)?;
        let _ = std::fs::remove_file(&tmp_path);
        Ok(bytes)
    })
    .await
    .map_err(ApiError::db)??;

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"tech_control_backup.db\"",
        )
        .body(Body::from(raw))
        .map_err(ApiError::db)
}

pub async fn import_backup(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<ApiOk>, ApiError> {
    let mut raw_opt: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?
    {
        if field.name() == Some("file") {
            let data = field
                .bytes()
                .await
                .map_err(|e| ApiError::BadRequest(e.to_string()))?
                .to_vec();
            raw_opt = Some(data);
            break;
        }
    }

    let raw = raw_opt.ok_or_else(|| {
        ApiError::BadRequest("Backup (.db) faylı göndərilməyib".to_string())
    })?;
    if raw.len() < 100 || !raw.starts_with(b"SQLite format 3\0") {
        return Err(ApiError::BadRequest(
            "Etibarlı SQLite (.db) backup faylı deyil".to_string(),
        ));
    }

    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let u_cnt = tokio::task::spawn_blocking(move || -> Result<i64, ApiError> {
        let conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;
        drop(conn);

        let tmp_restore = ctx_clone.db_path.with_extension("db.restore_tmp");
        std::fs::write(&tmp_restore, &raw).map_err(ApiError::db)?;

        let u_cnt: i64 = {
            let test_conn = match open_sqlite_conn(&tmp_restore) {
                Ok(c) => c,
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp_restore);
                    return Err(ApiError::BadRequest(format!("Bərpa xətası: {:?}", e)));
                }
            };
            match test_conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0)) {
                Ok(c) => c,
                Err(e) => {
                    drop(test_conn);
                    let _ = std::fs::remove_file(&tmp_restore);
                    return Err(ApiError::BadRequest(format!("Bərpa xətası: {}", e)));
                }
            }
        };

        if u_cnt <= 0 {
            let _ = std::fs::remove_file(&tmp_restore);
            return Err(ApiError::BadRequest(
                "Backup faylında istifadəçi cədvəli boşdur".to_string(),
            ));
        }

        for suf in ["-wal", "-shm"] {
            let aux = format!("{}{}", ctx_clone.db_path.display(), suf);
            let _ = std::fs::remove_file(aux);
        }
        std::fs::rename(&tmp_restore, &ctx_clone.db_path).map_err(ApiError::db)?;
        init_migrations(&ctx_clone.db_path)?;
        Ok(u_cnt)
    })
    .await
    .map_err(ApiError::db)??;

    if let Some(dsn) = ctx.pg_url.as_deref().filter(|s| !s.is_empty()) {
        let _pg = ctx.pg_sync_lock.lock().await;
        let _ = push_snapshot(&ctx.db_path, dsn).await;
    }

    Ok(Json(ApiOk {
        success: true,
        message: format!("Baza nüsxəsi bərpa edildi ({} istifadəçi)!", u_cnt),
        count: None,
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

fn normalize_chat_channel(channel: &str, user_id: &str) -> Result<String, ApiError> {
    let ch = channel.trim();
    let ch = if ch.is_empty() { "general" } else { ch };
    if ch == "general" {
        return Ok("general".to_string());
    }
    if let Some(rest) = ch.strip_prefix("dm:") {
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() == 2 && !parts[0].is_empty() && !parts[1].is_empty() && parts[0] != parts[1] {
            if user_id != parts[0] && user_id != parts[1] {
                return Err(ApiError::Forbidden(
                    "Başqa şəxsi söhbətə giriş icazəniz yoxdur".to_string(),
                ));
            }
            let mut pair = [parts[0], parts[1]];
            pair.sort();
            return Ok(format!("dm:{}:{}", pair[0], pair[1]));
        }
    }
    Err(ApiError::BadRequest("Yanlış çat kanalı".to_string()))
}

fn map_chat_row(r: &Row<'_>) -> rusqlite::Result<ChatMessageDto> {
    Ok(ChatMessageDto {
        id: r.get("id")?,
        channel: r.get("channel")?,
        sender_id: r.get("sender_id")?,
        sender_name: r.get("sender_name")?,
        sender_role: r.get::<_, Option<String>>("sender_role")?.unwrap_or_else(|| "OPERATOR".to_string()),
        sender_avatar: r.get::<_, Option<String>>("sender_avatar")?.unwrap_or_else(|| "👤".to_string()),
        message: r.get::<_, Option<String>>("message")?.unwrap_or_default(),
        photo_url: r.get("photo_url")?,
        item_code: r.get("item_code")?,
        item_name: r.get("item_name")?,
        media_type: r.get("media_type")?,
        media_url: r.get("media_url")?,
        file_name: r.get("file_name")?,
        file_size: r.get::<_, Option<i64>>("file_size")?.unwrap_or(0),
        duration_sec: r.get::<_, Option<i64>>("duration_sec")?.unwrap_or(0),
        created_at: r.get("created_at")?,
    })
}

#[derive(Deserialize)]
pub struct GetChatQuery {
    #[serde(default = "default_general_ch")]
    pub channel: String,
    #[serde(default = "default_limit")]
    pub limit: i64,
}

fn default_general_ch() -> String {
    "general".to_string()
}

fn default_limit() -> i64 {
    80
}

pub async fn get_chat_messages(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Query(q): Query<GetChatQuery>,
) -> Result<Json<ChatListResponse>, ApiError> {
    let ctx_clone = ctx.clone();

    let resp = tokio::task::spawn_blocking(move || -> Result<ChatListResponse, ApiError> {
        let conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        let norm_ch = normalize_chat_channel(&q.channel, &auth_user.id)?;
        let safe_limit = q.limit.clamp(1, 200);

        let mut stmt = conn.prepare(
            "SELECT * FROM (
                SELECT * FROM chat_messages
                WHERE channel = ?1
                ORDER BY created_at DESC
                LIMIT ?2
            ) ORDER BY created_at ASC",
        )?;
        let messages = stmt
            .query_map(params![norm_ch, safe_limit], map_chat_row)?
            .collect::<Result<Vec<_>, _>>()?;

        let p1 = format!("dm:{}:%", auth_user.id);
        let p2 = format!("dm:%:{}", auth_user.id);
        let mut c_stmt = conn.prepare(
            "SELECT channel, COUNT(*) AS cnt, MAX(created_at) AS last_at, MAX(id) AS last_id
             FROM chat_messages
             WHERE channel = 'general' OR channel LIKE ?1 OR channel LIKE ?2
             GROUP BY channel",
        )?;
        let mut channels_meta = HashMap::new();
        let meta_rows = c_stmt.query_map(params![p1, p2], |r| {
            Ok((
                r.get::<_, String>(0)?,
                ChatChannelMetaDto {
                    count: r.get(1)?,
                    last_at: r.get(2)?,
                    last_id: r.get(3)?,
                },
            ))
        })?;
        for row in meta_rows {
            let (ch, meta) = row?;
            channels_meta.insert(ch, meta);
        }

        Ok(ChatListResponse {
            success: true,
            channel: norm_ch,
            messages,
            channels_meta,
        })
    })
    .await
    .map_err(ApiError::db)??;

    Ok(Json(resp))
}

pub async fn send_chat_message(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<SendChatReq>,
) -> Result<Json<SendChatResponse>, ApiError> {
    let text = req.message.trim().to_string();
    let photo_url = req.photo_url.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let media_type = req
        .media_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| if photo_url.is_some() { Some("image".to_string()) } else { None });
    let media_url = req
        .media_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| photo_url.clone());
    let file_name = req.file_name.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let item_code = req.item_code.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let mut item_name = req.item_name.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);

    if text.is_empty() && media_url.is_none() && item_code.is_none() {
        return Err(ApiError::BadRequest(
            "Boş mesaj göndərmək olmaz".to_string(),
        ));
    }
    if text.chars().count() > 1500 {
        return Err(ApiError::BadRequest(
            "Mesaj çox uzundur (maksimum 1500 simvol)".to_string(),
        ));
    }

    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let created = tokio::task::spawn_blocking(move || -> Result<ChatMessageDto, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        let norm_ch = normalize_chat_channel(&req.channel, &auth_user.id)?;
        let now = now_iso();
        let msg_id = format!("msg_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);

        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if let Some(code) = &item_code {
            if item_name.is_none() {
                if let Some((n, u)) = tx
                    .query_row(
                        "SELECT name, unit_number FROM items WHERE code = ?1",
                        params![code],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
                    )
                    .optional()?
                {
                    item_name = Some(format!("{} #{:02}", n, u));
                }
            }
        }

        let role = if auth_user.role.is_empty() {
            "OPERATOR".to_string()
        } else {
            auth_user.role.clone()
        };
        let avatar = if auth_user.avatar.is_empty() {
            "👤".to_string()
        } else {
            auth_user.avatar.clone()
        };

        tx.execute(
            "INSERT INTO chat_messages (
                id, channel, sender_id, sender_name, sender_role, sender_avatar,
                message, photo_url, item_code, item_name,
                media_type, media_url, file_name, file_size, duration_sec, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                msg_id,
                norm_ch,
                auth_user.id,
                auth_user.name,
                role,
                avatar,
                text,
                photo_url,
                item_code,
                item_name,
                media_type,
                media_url,
                file_name,
                req.file_size,
                req.duration_sec,
                now
            ],
        )?;
        tx.commit()?;
        checkpoint_wal(&conn);

        Ok(ChatMessageDto {
            id: msg_id,
            channel: norm_ch,
            sender_id: auth_user.id,
            sender_name: auth_user.name,
            sender_role: role,
            sender_avatar: avatar,
            message: text,
            photo_url,
            item_code,
            item_name,
            media_type,
            media_url,
            file_name,
            file_size: req.file_size,
            duration_sec: req.duration_sec,
            created_at: now,
        })
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(SendChatResponse {
        success: true,
        message_obj: created,
    }))
}

pub async fn delete_chat_message(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(msg_id): Path<String>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let deleted_id = tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let sender_id: Option<String> = tx
            .query_row(
                "SELECT sender_id FROM chat_messages WHERE id = ?1",
                params![msg_id],
                |r| r.get(0),
            )
            .optional()?;
        let sender_id = sender_id.ok_or_else(|| ApiError::NotFound("Mesaj tapılmadı".to_string()))?;
        if sender_id != auth_user.id && auth_user.role != "ADMIN" {
            return Err(ApiError::Forbidden(
                "Yalnız öz mesajınızı və ya Admin mesajları silə bilər".to_string(),
            ));
        }
        tx.execute("DELETE FROM chat_messages WHERE id = ?1", params![msg_id])?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(msg_id)
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(ApiOk {
        success: true,
        message: "Mesaj silindi".to_string(),
        count: None,
        kit_id: None,
        codes: None,
        deleted_id: Some(deleted_id),
        units_count: None,
    }))
}
