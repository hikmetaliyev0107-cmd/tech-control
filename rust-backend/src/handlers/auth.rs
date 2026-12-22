use axum::{
    extract::State,
    http::HeaderMap,
    Json,
};
use rusqlite::params;
use tech_control_shared::{
    AdminResetPasswordReq, ApiOk, ChangePasswordReq, LoginReq, LoginResponse, LoginUserDto,
    LoginUsersResponse, MeResponse, UpdateUsersReq,
};

use crate::{
    auth::{
        extract_token, generate_token, hash_password, require_admin, require_auth,
        verify_password, UserRow,
    },
    db::{checkpoint_wal, now_iso, AppContext},
    error::ApiError,
    pg_sync::push_snapshot,
};

pub async fn auth_users(State(ctx): State<AppContext>) -> Result<Json<LoginUsersResponse>, ApiError> {
    let ctx_clone = ctx.clone();
    let users = tokio::task::spawn_blocking(move || -> Result<Vec<LoginUserDto>, ApiError> {
        let conn = ctx_clone.open_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, role, COALESCE(avatar,'🎬'), COALESCE(password_hash,'')
             FROM users ORDER BY id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let pw_hash: String = r.get(4)?;
                Ok(LoginUserDto {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    role: r.get(2)?,
                    avatar: r.get(3)?,
                    has_password: !pw_hash.is_empty(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
    .await
    .map_err(ApiError::db)??;

    Ok(Json(LoginUsersResponse {
        success: true,
        users,
    }))
}

pub async fn auth_login(
    State(ctx): State<AppContext>,
    Json(req): Json<LoginReq>,
) -> Result<Json<LoginResponse>, ApiError> {
    let pw = req.password.trim().to_string();
    if pw.chars().count() < 4 {
        return Err(ApiError::BadRequest(
            "Şifrə ən azı 4 simvol olmalıdır".to_string(),
        ));
    }

    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();
    let user_id = req.user_id.clone();

    let resp = tokio::task::spawn_blocking(move || -> Result<LoginResponse, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;

        let row: Option<UserRow> = tx
            .query_row(
                "SELECT id, name, role, COALESCE(phone,''), COALESCE(avatar,'👤'), COALESCE(password_hash,''), COALESCE(created_at,'')
                 FROM users WHERE id = ?1",
                params![user_id],
                |r| {
                    Ok(UserRow {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        role: r.get(2)?,
                        phone: r.get(3)?,
                        avatar: r.get(4)?,
                        password_hash: r.get(5)?,
                        created_at: r.get(6)?,
                    })
                },
            )
            .ok();

        let mut user = row.ok_or_else(|| ApiError::NotFound("İstifadəçi tapılmadı".to_string()))?;
        let first_setup;
        if user.password_hash.is_empty() {
            let new_hash = hash_password(&pw);
            tx.execute(
                "UPDATE users SET password_hash = ?1 WHERE id = ?2",
                params![new_hash, user.id],
            )?;
            user.password_hash = new_hash;
            first_setup = true;
        } else {
            if !verify_password(&pw, &user.password_hash) {
                return Err(ApiError::Unauthorized(
                    "Şifrə yanlışdır! Başqa istifadəçinin hesabına daxil ola bilməzsiniz.".to_string(),
                ));
            }
            first_setup = false;
        }

        let token = generate_token();
        let expires_at = (chrono::Utc::now() + chrono::Duration::days(14)).to_rfc3339();
        tx.execute(
            "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![token, user.id, now, expires_at],
        )?;
        tx.commit()?;
        checkpoint_wal(&conn);

        Ok(LoginResponse {
            success: true,
            token,
            first_setup,
            user: user.sanitize(),
        })
    })
    .await
    .map_err(ApiError::db)??;

    if let Some(dsn) = ctx.pg_url.as_deref().filter(|s| !s.is_empty()) {
        let _pg = ctx.pg_sync_lock.lock().await;
        if let Err(e) = push_snapshot(&ctx.db_path, dsn).await {
            eprintln!("[WARN] Cloud DB sync failed after login: {}", e);
        }
    }

    Ok(Json(resp))
}

pub async fn auth_me(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<MeResponse>, ApiError> {
    let ctx_clone = ctx.clone();
    let user = tokio::task::spawn_blocking(move || -> Result<UserRow, ApiError> {
        let conn = ctx_clone.open_conn()?;
        require_auth(&conn, &headers)
    })
    .await
    .map_err(ApiError::db)??;

    Ok(Json(MeResponse {
        success: true,
        user: user.sanitize(),
    }))
}

pub async fn auth_change_password(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let new_pw = req.new_password.trim().to_string();
    if new_pw.chars().count() < 4 {
        return Err(ApiError::BadRequest(
            "Yeni şifrə ən azı 4 simvol olmalıdır".to_string(),
        ));
    }

    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();
    let cur_pw = req.current_password.trim().to_string();

    let current_tok = extract_token(&headers).unwrap_or_default();

    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        if !auth_user.password_hash.is_empty() && !verify_password(&cur_pw, &auth_user.password_hash) {
            return Err(ApiError::Unauthorized("Mövcud şifrə yanlışdır!".to_string()));
        }

        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE users SET password_hash = ?1 WHERE id = ?2",
            params![hash_password(&new_pw), auth_user.id],
        )?;
        tx.execute(
            "DELETE FROM sessions WHERE user_id = ?1 AND token != ?2",
            params![auth_user.id, current_tok],
        )?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    if let Some(dsn) = ctx.pg_url.as_deref().filter(|s| !s.is_empty()) {
        let _pg = ctx.pg_sync_lock.lock().await;
        let _ = push_snapshot(&ctx.db_path, dsn).await;
    }

    Ok(Json(ApiOk {
        success: true,
        message: "Şifrəniz uğurla yeniləndi 🔒".to_string(),
        count: None,
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn auth_admin_reset_password(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<AdminResetPasswordReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let target_name = tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;

        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let name: Option<String> = tx
            .query_row(
                "SELECT name FROM users WHERE id = ?1",
                params![req.target_user_id],
                |r| r.get(0),
            )
            .ok();
        let name = name.ok_or_else(|| ApiError::NotFound("İstifadəçi tapılmadı".to_string()))?;

        tx.execute(
            "UPDATE users SET password_hash = '' WHERE id = ?1",
            params![req.target_user_id],
        )?;
        tx.execute(
            "DELETE FROM sessions WHERE user_id = ?1",
            params![req.target_user_id],
        )?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(name)
    })
    .await
    .map_err(ApiError::db)??;

    if let Some(dsn) = ctx.pg_url.as_deref().filter(|s| !s.is_empty()) {
        let _pg = ctx.pg_sync_lock.lock().await;
        let _ = push_snapshot(&ctx.db_path, dsn).await;
    }

    Ok(Json(ApiOk {
        success: true,
        message: format!(
            "{} üçün şifrə sıfırlandı (növbəti girişdə yeni şifrə qoyacaq)",
            target_name
        ),
        count: None,
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn auth_logout(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<ApiOk>, ApiError> {
    if let Some(tok) = extract_token(&headers) {
        let _guard = ctx.db_lock.lock().await;
        let ctx_clone = ctx.clone();
        tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
            let conn = ctx_clone.open_conn()?;
            conn.execute("DELETE FROM sessions WHERE token = ?1", params![tok])?;
            checkpoint_wal(&conn);
            Ok(())
        })
        .await
        .map_err(ApiError::db)??;

        if let Some(dsn) = ctx.pg_url.as_deref().filter(|s| !s.is_empty()) {
            let _pg = ctx.pg_sync_lock.lock().await;
            let _ = push_snapshot(&ctx.db_path, dsn).await;
        }
    }

    Ok(Json(ApiOk {
        success: true,
        message: "Çıxış edildi".to_string(),
        count: None,
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn update_users(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<UpdateUsersReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        let is_admin = auth_user.role == "ADMIN";

        const ALLOWED_ROLES: [&str; 6] = [
            "OPERATOR",
            "İŞIQ RƏSSAMI",
            "TEXNİK",
            "REJİSSOR",
            "ADMIN",
            "VIEWER",
        ];

        for u in &req.users {
            if let Some(r) = u.role.as_deref() {
                if !ALLOWED_ROLES.contains(&r) {
                    return Err(ApiError::BadRequest(format!(
                        "İcazə verilməyən rol: {}",
                        r
                    )));
                }
            }
            if !is_admin {
                if u.id != auth_user.id {
                    return Err(ApiError::Forbidden(
                        "Başqa əməkdaşın profilini yalnız Admin dəyişə bilər!".to_string(),
                    ));
                }
                if u.role.as_deref().unwrap_or("").to_uppercase() == "ADMIN" {
                    return Err(ApiError::Forbidden(
                        "ADMIN rolunu yalnız mövcud Admin təyin edə bilər!".to_string(),
                    ));
                }
            }
        }

        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for u in &req.users {
            let mut new_role = u.role.clone();
            if !is_admin && new_role.as_deref() == Some("ADMIN") {
                new_role = Some(auth_user.role.clone());
            }
            tx.execute(
                "UPDATE users
                 SET name = ?1,
                     role = COALESCE(?2, role),
                     phone = COALESCE(?3, phone),
                     avatar = COALESCE(?4, avatar)
                 WHERE id = ?5",
                params![u.name, new_role, u.phone, u.avatar, u.id],
            )?;
        }

        let admin_cnt: i64 = tx.query_row(
            "SELECT COUNT(*) FROM users WHERE role = 'ADMIN'",
            [],
            |r| r.get(0),
        )?;
        if admin_cnt < 1 {
            return Err(ApiError::BadRequest(
                "Sistemdə ən azı 1 nəfər ADMIN qalmalıdır! Adminlikdən çıxanda yerinizə başqa bir əməkdaşı ADMIN seçin.".to_string(),
            ));
        }

        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    if let Some(dsn) = ctx.pg_url.as_deref().filter(|s| !s.is_empty()) {
        let _pg = ctx.pg_sync_lock.lock().await;
        let _ = push_snapshot(&ctx.db_path, dsn).await;
    }

    Ok(Json(ApiOk {
        success: true,
        message: "İstifadəçi məlumatları yeniləndi".to_string(),
        count: None,
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}
