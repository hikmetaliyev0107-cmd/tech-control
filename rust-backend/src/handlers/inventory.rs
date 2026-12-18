use axum::{
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use rusqlite::{params, OptionalExtension, Row, Transaction};
use serde::Deserialize;
use serde_json::json;
use tech_control_shared::{
    ApiOk, AppStateDto, BulkCheckoutReq, BulkHandoverReq, BulkReturnReq, ChatMetaDto, CheckoutReq,
    CreateItemReq, CreateKitReq, DamageDto, HandoverReq, HistoryDto, ItemDto,
    ItemHistoryResponse, KitAddItemsReq, KitCheckoutReq, KitDto, KitItemDto, KitRemoveItemReq,
    KitReturnReq, MissingKitItemDto, ResolveDamageReq, ReturnReq, StatsDto, StudioDto,
    UpdateItemStatusReq, UserDto, APP_VERSION,
};

use crate::{
    auth::{extract_token, require_admin, require_auth, resolve_session_user},
    db::{checkpoint_wal, now_iso, AppContext},
    error::ApiError,
};

#[derive(Debug, Clone)]
struct ItemRow {
    id: String,
    code: String,
    category: String,
    name: String,
    unit_number: i64,
    current_location: Option<String>,
    current_holder_id: Option<String>,
    status: String,
    condition: String,
}

fn map_item_row(r: &Row<'_>) -> rusqlite::Result<ItemRow> {
    Ok(ItemRow {
        id: r.get("id")?,
        code: r.get("code")?,
        category: r.get("category")?,
        name: r.get("name")?,
        unit_number: r.get("unit_number")?,
        current_location: r.get("current_location")?,
        current_holder_id: r.get("current_holder_id")?,
        status: r.get("status")?,
        condition: r.get("condition")?,
    })
}

fn map_history_dto(r: &Row<'_>) -> rusqlite::Result<HistoryDto> {
    Ok(HistoryDto {
        id: r.get("id")?,
        action: r.get("action")?,
        item_code: r.get("item_code")?,
        item_name: r.get("item_name")?,
        unit_number: r.get("unit_number")?,
        user_id: r.get("user_id")?,
        user_name: r.get("user_name")?,
        from_user_id: r.get("from_user_id")?,
        from_user_name: r.get("from_user_name")?,
        to_user_id: r.get("to_user_id")?,
        to_user_name: r.get("to_user_name")?,
        from_location: r.get("from_location")?,
        studio_name: r.get("studio_name")?,
        note: r.get("note")?,
        timestamp: r.get("timestamp")?,
    })
}

fn ok_msg(message: String) -> Json<ApiOk> {
    Json(ApiOk {
        success: true,
        message,
        count: None,
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    })
}

fn fetch_studio_name(tx: &Transaction<'_>, studio_id: &str) -> Result<String, ApiError> {
    let s: Option<String> = tx
        .query_row(
            "SELECT name FROM studios WHERE id = ?1",
            params![studio_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(s.unwrap_or_else(|| "S1 — Fatimiyyə".to_string()))
}

fn fetch_user_name(tx: &Transaction<'_>, user_id: &str) -> Result<Option<String>, ApiError> {
    tx.query_row("SELECT name FROM users WHERE id = ?1", params![user_id], |r| {
        r.get(0)
    })
    .optional()
    .map_err(Into::into)
}

pub async fn get_state(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<AppStateDto>, ApiError> {
    let token = extract_token(&headers);
    let ctx_clone = ctx.clone();

    let state = tokio::task::spawn_blocking(move || -> Result<AppStateDto, ApiError> {
        let conn = ctx_clone.open_conn()?;
        let auth_user = resolve_session_user(&conn, token.as_deref())?;
        let is_admin = auth_user
            .as_ref()
            .map(|u| u.role == "ADMIN")
            .unwrap_or(false);

        let mut stmt = conn.prepare("SELECT id, code, name, COALESCE(description,'') FROM studios ORDER BY id")?;
        let studios = stmt
            .query_map([], |r| {
                Ok(StudioDto {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    description: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = conn.prepare(
            "SELECT id, name, role, COALESCE(phone,''), COALESCE(avatar,'👤'), COALESCE(created_at,''), COALESCE(password_hash,'')
             FROM users ORDER BY id",
        )?;
        let users = stmt
            .query_map([], |r| {
                let pw: String = r.get(6)?;
                Ok(UserDto {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    role: r.get(2)?,
                    phone: r.get(3)?,
                    avatar: r.get(4)?,
                    created_at: r.get(5)?,
                    has_password: !pw.is_empty(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = conn.prepare(
            "SELECT id, code, category, name, unit_number, total_units,
                    home_location, current_location, COALESCE(is_stationary, 0),
                    current_holder_id, status, COALESCE(condition,'good'),
                    COALESCE(note,''), photo_url, last_action_date, last_action_by,
                    active_kit_id, active_kit_name
             FROM items ORDER BY category, name, unit_number",
        )?;
        let items = stmt
            .query_map([], |r| {
                let stat_int: i64 = r.get(8)?;
                Ok(ItemDto {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    category: r.get(2)?,
                    name: r.get(3)?,
                    unit_number: r.get(4)?,
                    total_units: r.get(5)?,
                    home_location: r.get(6)?,
                    current_location: r.get(7)?,
                    is_stationary: stat_int != 0,
                    current_holder_id: r.get(9)?,
                    status: r.get(10)?,
                    condition: r.get(11)?,
                    note: r.get(12)?,
                    photo_url: r.get(13)?,
                    last_action_date: r.get(14)?,
                    last_action_by: r.get(15)?,
                    active_kit_id: r.get(16)?,
                    active_kit_name: r.get(17)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = conn.prepare(
            "SELECT id, name, COALESCE(description,''), COALESCE(icon,'🎒'), created_by, COALESCE(created_at,'')
             FROM kits ORDER BY created_at DESC",
        )?;
        let raw_kits: Vec<(String, String, String, String, Option<String>, String)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut kits = Vec::with_capacity(raw_kits.len());
        for (kid, kname, kdesc, kicon, kby, kat) in raw_kits {
            let mut ki_stmt = conn.prepare(
                "SELECT category, model_name, quantity FROM kit_items WHERE kit_id = ?1",
            )?;
            let kit_items = ki_stmt
                .query_map(params![kid], |r| {
                    Ok(KitItemDto {
                        category: r.get(0)?,
                        model_name: r.get(1)?,
                        quantity: r.get(2)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let mut is_fully_available = true;
            let mut missing_items = Vec::new();
            for ki in &kit_items {
                let avail_cnt: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM items WHERE name = ?1 AND status = 'available'",
                    params![ki.model_name],
                    |r| r.get(0),
                )?;
                if avail_cnt < ki.quantity {
                    is_fully_available = false;
                    missing_items.push(MissingKitItemDto {
                        model: ki.model_name.clone(),
                        needed: ki.quantity,
                        available: avail_cnt,
                    });
                }
            }

            kits.push(KitDto {
                id: kid,
                name: kname,
                description: kdesc,
                icon: kicon,
                created_by: kby,
                created_at: kat,
                items: kit_items,
                is_available: is_fully_available,
                missing_items,
            });
        }

        let mut stmt = conn.prepare(
            "SELECT id, item_code, item_name, unit_number, reported_by_id, reported_by_name,
                    responsible_user_id, responsible_user_name, severity, COALESCE(description,''),
                    photo_url, created_at, COALESCE(resolved,0), resolved_at, resolved_by, resolve_note
             FROM damages ORDER BY created_at DESC",
        )?;
        let damages = stmt
            .query_map([], |r| {
                let res_int: i64 = r.get(12)?;
                Ok(DamageDto {
                    id: r.get(0)?,
                    item_code: r.get(1)?,
                    item_name: r.get(2)?,
                    unit_number: r.get(3)?,
                    reported_by_id: r.get(4)?,
                    reported_by_name: r.get(5)?,
                    responsible_user_id: r.get(6)?,
                    responsible_user_name: r.get(7)?,
                    severity: r.get(8)?,
                    description: r.get(9)?,
                    photo_url: r.get(10)?,
                    created_at: r.get(11)?,
                    resolved: res_int != 0,
                    resolved_at: r.get(13)?,
                    resolved_by: r.get(14)?,
                    resolve_note: r.get(15)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let history = if is_admin {
            let mut h_stmt = conn.prepare("SELECT * FROM history ORDER BY timestamp DESC LIMIT 250")?;
            let rows = h_stmt
                .query_map([], map_history_dto)?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        } else {
            Vec::new()
        };

        let total = items.len();
        let in_use = items.iter().filter(|i| i.status == "in_use").count();
        let available = items.iter().filter(|i| i.status == "available").count();
        let damaged = damages.iter().filter(|d| !d.resolved).count();

        let chat_meta = if let Some(u) = &auth_user {
            let p1 = format!("dm:{}:%", u.id);
            let p2 = format!("dm:%:{}", u.id);
            let latest: Option<(String, String, String, String)> = conn
                .query_row(
                    "SELECT id, channel, sender_id, created_at FROM chat_messages
                     WHERE channel = 'general' OR channel LIKE ?1 OR channel LIKE ?2
                     ORDER BY created_at DESC LIMIT 1",
                    params![p1, p2],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let total_chat: i64 = conn.query_row(
                "SELECT COUNT(*) FROM chat_messages
                 WHERE channel = 'general' OR channel LIKE ?1 OR channel LIKE ?2",
                params![p1, p2],
                |r| r.get(0),
            )?;
            let (latest_id, latest_channel, latest_sender_id, latest_at) =
                latest.unwrap_or_default();
            Some(ChatMetaDto {
                total: total_chat,
                latest_id,
                latest_at,
                latest_sender_id,
                latest_channel,
            })
        } else {
            None
        };

        Ok(AppStateDto {
            app_version: APP_VERSION.to_string(),
            runtime: "rust".to_string(),
            studios,
            users,
            items,
            kits,
            damages,
            history,
            chat_meta,
            stats: StatsDto {
                total,
                in_use,
                available,
                damaged,
            },
        })
    })
    .await
    .map_err(ApiError::db)??;

    Ok(Json(state))
}

pub async fn action_checkout(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<CheckoutReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let msg = tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        if auth_user.role == "VIEWER" {
            return Err(ApiError::Forbidden(
                "Viewer rejimində avadanlıq götürmək olmaz".to_string(),
            ));
        }
        if !req.user_id.is_empty() && req.user_id != auth_user.id {
            return Err(ApiError::Forbidden(
                "Başqa istifadəçinin adından avadanlıq götürə bilməzsiniz!".to_string(),
            ));
        }

        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let item: Option<ItemRow> = tx
            .query_row(
                "SELECT * FROM items WHERE code = ?1",
                params![req.item_code],
                map_item_row,
            )
            .optional()?;
        let item = item.ok_or_else(|| ApiError::NotFound("Avadanlıq tapılmadı".to_string()))?;

        if item.status != "available" {
            let h_name = match &item.current_holder_id {
                Some(hid) => fetch_user_name(&tx, hid)?.unwrap_or_else(|| "digər şəxs".to_string()),
                None => "digər şəxs".to_string(),
            };
            return Err(ApiError::Conflict(format!(
                "Bu avadanlıq artıq götürülüb! (Hazırda {}-dadır)",
                h_name
            )));
        }

        tx.execute(
            "UPDATE items
             SET status = 'in_use',
                 current_holder_id = ?1,
                 active_kit_id = NULL,
                 active_kit_name = NULL,
                 last_action_date = ?2,
                 last_action_by = ?3
             WHERE code = ?4",
            params![auth_user.id, now, auth_user.name, req.item_code],
        )?;

        tx.execute(
            "INSERT INTO history (id, action, item_code, item_name, unit_number, user_id, user_name, from_location, note, timestamp)
             VALUES (?1, 'checkout', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                uuid::Uuid::new_v4().to_string(),
                item.code,
                item.name,
                item.unit_number,
                auth_user.id,
                auth_user.name,
                item.current_location,
                req.note,
                now
            ],
        )?;

        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(format!("{} #{} uğurla götürüldü", item.name, item.unit_number))
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg(msg))
}

pub async fn action_handover(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<HandoverReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let msg = tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        if auth_user.role == "VIEWER" {
            return Err(ApiError::Forbidden(
                "Viewer rejimində təhvil almaq olmaz".to_string(),
            ));
        }
        if !req.to_user_id.is_empty() && req.to_user_id != auth_user.id {
            return Err(ApiError::Forbidden(
                "Başqa istifadəçinin adından təhvil ala bilməzsiniz!".to_string(),
            ));
        }

        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let item = tx
            .query_row(
                "SELECT * FROM items WHERE code = ?1",
                params![req.item_code],
                map_item_row,
            )
            .optional()?
            .ok_or_else(|| ApiError::NotFound("Avadanlıq tapılmadı".to_string()))?;

        let prev_holder_id = item.current_holder_id.clone();
        let from_name = match &prev_holder_id {
            Some(hid) => fetch_user_name(&tx, hid)?.unwrap_or_else(|| "S1 Anbar".to_string()),
            None => "S1 Anbar".to_string(),
        };

        let has_photo = req
            .damage_photo_url
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !req.damage_note.trim().is_empty() || has_photo {
            let desc = if req.damage_note.trim().is_empty() {
                "Təhvil zamanı qüsur qeydə alındı".to_string()
            } else {
                req.damage_note.clone()
            };
            tx.execute(
                "INSERT INTO damages (
                    id, item_code, item_name, unit_number,
                    reported_by_id, reported_by_name,
                    responsible_user_id, responsible_user_name,
                    severity, description, photo_url, created_at, resolved
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'Təhvil qüsuru', ?9, ?10, ?11, 0)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    item.code,
                    item.name,
                    item.unit_number,
                    auth_user.id,
                    auth_user.name,
                    prev_holder_id,
                    from_name,
                    desc,
                    req.damage_photo_url,
                    now
                ],
            )?;
            tx.execute(
                "UPDATE items SET condition = 'minor_defect' WHERE code = ?1",
                params![item.code],
            )?;
        }

        let last_by = format!("{} (Təhvil aldı: {})", auth_user.name, from_name);
        tx.execute(
            "UPDATE items
             SET status = 'in_use',
                 current_holder_id = ?1,
                 active_kit_id = NULL,
                 active_kit_name = NULL,
                 last_action_date = ?2,
                 last_action_by = ?3
             WHERE code = ?4",
            params![auth_user.id, now, last_by, item.code],
        )?;

        tx.execute(
            "INSERT INTO history (id, action, item_code, item_name, unit_number, from_user_id, from_user_name, to_user_id, to_user_name, note, timestamp)
             VALUES (?1, 'handover', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                uuid::Uuid::new_v4().to_string(),
                item.code,
                item.name,
                item.unit_number,
                prev_holder_id,
                from_name,
                auth_user.id,
                auth_user.name,
                req.damage_note,
                now
            ],
        )?;

        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(format!(
            "Məsuliyyət rəsmi olaraq {} üzərinə keçdi",
            auth_user.name
        ))
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg(msg))
}

pub async fn action_return(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<ReturnReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let msg = tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;

        let item = tx
            .query_row(
                "SELECT * FROM items WHERE code = ?1",
                params![req.item_code],
                map_item_row,
            )
            .optional()?
            .ok_or_else(|| ApiError::NotFound("Avadanlıq tapılmadı".to_string()))?;

        if let Some(hid) = &item.current_holder_id {
            if hid != &auth_user.id && auth_user.role != "ADMIN" {
                return Err(ApiError::Forbidden(
                    "Bu avadanlıq başqasının üzərindədir — yalnız sahibi və ya Admin qaytara bilər"
                        .to_string(),
                ));
            }
        }

        let studio_id = if req.studio_id.trim().is_empty() {
            "s1".to_string()
        } else {
            req.studio_id.clone()
        };
        let studio_name = fetch_studio_name(&tx, &studio_id)?;

        let has_photo = req
            .damage_photo_url
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !req.damage_note.trim().is_empty() || has_photo || req.condition_status != "good" {
            let desc = if req.damage_note.trim().is_empty() {
                "Qaytarılmada qüsur qeydə alındı".to_string()
            } else {
                req.damage_note.clone()
            };
            tx.execute(
                "INSERT INTO damages (
                    id, item_code, item_name, unit_number,
                    reported_by_id, reported_by_name,
                    responsible_user_id, responsible_user_name,
                    severity, description, photo_url, created_at, resolved
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'Qaytarılma zədəsi', ?9, ?10, ?11, 0)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    item.code,
                    item.name,
                    item.unit_number,
                    auth_user.id,
                    auth_user.name,
                    auth_user.id,
                    auth_user.name,
                    desc,
                    req.damage_photo_url,
                    now
                ],
            )?;
            let cond = if req.condition_status.is_empty() {
                "minor_defect"
            } else {
                &req.condition_status
            };
            tx.execute(
                "UPDATE items SET condition = ?1 WHERE code = ?2",
                params![cond, item.code],
            )?;
        }

        let last_by = format!("{} ({} qaytardı)", auth_user.name, studio_name);
        tx.execute(
            "UPDATE items
             SET status = 'available',
                 current_holder_id = NULL,
                 active_kit_id = NULL,
                 active_kit_name = NULL,
                 current_location = ?1,
                 last_action_date = ?2,
                 last_action_by = ?3
             WHERE code = ?4",
            params![studio_id, now, last_by, item.code],
        )?;

        tx.execute(
            "INSERT INTO history (id, action, item_code, item_name, unit_number, user_id, user_name, studio_name, note, timestamp)
             VALUES (?1, 'return', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                uuid::Uuid::new_v4().to_string(),
                item.code,
                item.name,
                item.unit_number,
                auth_user.id,
                auth_user.name,
                studio_name,
                req.damage_note,
                now
            ],
        )?;

        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(format!(
            "{} #{} {} qaytarıldı",
            item.name, item.unit_number, studio_name
        ))
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg(msg))
}

pub async fn action_bulk_checkout(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<BulkCheckoutReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let codes: Vec<String> = req
        .item_codes
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if codes.is_empty() {
        return Err(ApiError::BadRequest(
            "Heç bir avadanlıq seçilməyib".to_string(),
        ));
    }

    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let count = tokio::task::spawn_blocking(move || -> Result<usize, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        if auth_user.role == "VIEWER" {
            return Err(ApiError::Forbidden(
                "Viewer rejimində avadanlıq götürmək olmaz".to_string(),
            ));
        }

        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut items_to_take = Vec::with_capacity(codes.len());
        for code in &codes {
            let item = tx
                .query_row("SELECT * FROM items WHERE code = ?1", params![code], map_item_row)
                .optional()?
                .ok_or_else(|| ApiError::NotFound(format!("Avadanlıq tapılmadı: {}", code)))?;
            if item.status != "available" {
                return Err(ApiError::Conflict(format!(
                    "'{}' ({}) artıq istifadədədir",
                    item.name, code
                )));
            }
            items_to_take.push(item);
        }

        let cnt = items_to_take.len();
        let default_note = if req.note.trim().is_empty() {
            format!("Toplu götürülmə ({} ədəd)", cnt)
        } else {
            req.note
        };
        for item in &items_to_take {
            tx.execute(
                "UPDATE items
                 SET status = 'in_use',
                     current_holder_id = ?1,
                     active_kit_id = NULL,
                     active_kit_name = NULL,
                     last_action_date = ?2,
                     last_action_by = ?3
                 WHERE code = ?4",
                params![auth_user.id, now, auth_user.name, item.code],
            )?;
            tx.execute(
                "INSERT INTO history (id, action, item_code, item_name, unit_number, user_id, user_name, from_location, note, timestamp)
                 VALUES (?1, 'checkout', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    item.code,
                    item.name,
                    item.unit_number,
                    auth_user.id,
                    auth_user.name,
                    item.current_location,
                    default_note,
                    now
                ],
            )?;
        }
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(cnt)
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(ApiOk {
        success: true,
        message: format!("{} ədəd avadanlıq bir dəfəlik adınıza keçirildi!", count),
        count: Some(count),
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn action_bulk_return(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<BulkReturnReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let codes: Vec<String> = req
        .item_codes
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if codes.is_empty() {
        return Err(ApiError::BadRequest(
            "Qaytarılacaq avadanlıq seçilməyib".to_string(),
        ));
    }

    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let (cnt, studio_name) = tokio::task::spawn_blocking(move || -> Result<(usize, String), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let studio_id = if req.studio_id.trim().is_empty() {
            "s1".to_string()
        } else {
            req.studio_id
        };
        let studio_name = fetch_studio_name(&tx, &studio_id)?;

        let mut items_to_ret = Vec::with_capacity(codes.len());
        for code in &codes {
            let item = tx
                .query_row("SELECT * FROM items WHERE code = ?1", params![code], map_item_row)
                .optional()?
                .ok_or_else(|| ApiError::NotFound(format!("Avadanlıq tapılmadı: {}", code)))?;
            if let Some(hid) = &item.current_holder_id {
                if hid != &auth_user.id && auth_user.role != "ADMIN" {
                    return Err(ApiError::Forbidden(format!(
                        "'{}' başqasının üzərindədir",
                        item.name
                    )));
                }
            }
            items_to_ret.push(item);
        }

        let cnt = items_to_ret.len();
        let last_by = format!("{} ({} qaytardı)", auth_user.name, studio_name);
        let note = if req.note.trim().is_empty() {
            format!("Toplu qaytarılma ({} ədəd)", cnt)
        } else {
            req.note
        };
        for item in &items_to_ret {
            tx.execute(
                "UPDATE items
                 SET status = 'available',
                     current_holder_id = NULL,
                     active_kit_id = NULL,
                     active_kit_name = NULL,
                     current_location = ?1,
                     last_action_date = ?2,
                     last_action_by = ?3
                 WHERE code = ?4",
                params![studio_id, now, last_by, item.code],
            )?;
            tx.execute(
                "INSERT INTO history (id, action, item_code, item_name, unit_number, user_id, user_name, studio_name, note, timestamp)
                 VALUES (?1, 'return', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    item.code,
                    item.name,
                    item.unit_number,
                    auth_user.id,
                    auth_user.name,
                    studio_name,
                    note,
                    now
                ],
            )?;
        }
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok((cnt, studio_name))
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(ApiOk {
        success: true,
        message: format!(
            "{} ədəd avadanlıq {} məkanına bir dəfəlik təhvil verildi!",
            cnt, studio_name
        ),
        count: Some(cnt),
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn action_bulk_handover(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<BulkHandoverReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let codes: Vec<String> = req
        .item_codes
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if codes.is_empty() {
        return Err(ApiError::BadRequest(
            "Heç bir avadanlıq seçilməyib".to_string(),
        ));
    }

    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let moved = tokio::task::spawn_blocking(move || -> Result<usize, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        if auth_user.role == "VIEWER" {
            return Err(ApiError::Forbidden(
                "Viewer rejimində təhvil almaq olmaz".to_string(),
            ));
        }

        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let note = if req.note.trim().is_empty() {
            "Toplu təhvil alma".to_string()
        } else {
            req.note
        };

        let mut moved = 0usize;
        for code in &codes {
            let Some(item) = tx
                .query_row("SELECT * FROM items WHERE code = ?1", params![code], map_item_row)
                .optional()?
            else {
                continue;
            };
            if item.current_holder_id.as_deref() == Some(auth_user.id.as_str()) {
                continue;
            }
            let from_name = match &item.current_holder_id {
                Some(hid) => fetch_user_name(&tx, hid)?.unwrap_or_else(|| "S1 Anbar".to_string()),
                None => "S1 Anbar".to_string(),
            };
            let last_by = format!("{} (Təhvil aldı: {})", auth_user.name, from_name);
            tx.execute(
                "UPDATE items
                 SET status = 'in_use',
                     current_holder_id = ?1,
                     active_kit_id = NULL,
                     active_kit_name = NULL,
                     last_action_date = ?2,
                     last_action_by = ?3
                 WHERE code = ?4",
                params![auth_user.id, now, last_by, item.code],
            )?;
            tx.execute(
                "INSERT INTO history (id, action, item_code, item_name, unit_number, from_user_id, from_user_name, to_user_id, to_user_name, note, timestamp)
                 VALUES (?1, 'handover', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    item.code,
                    item.name,
                    item.unit_number,
                    item.current_holder_id,
                    from_name,
                    auth_user.id,
                    auth_user.name,
                    note,
                    now
                ],
            )?;
            moved += 1;
        }
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(moved)
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(ApiOk {
        success: true,
        message: format!(
            "{} ədəd avadanlıq bir dəfəlik adınıza təhvil alındı!",
            moved
        ),
        count: Some(moved),
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn action_kit_checkout(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<KitCheckoutReq>,
) -> Result<Response, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    enum KitCheckoutResult {
        Ok { kit_name: String, count: usize },
        Missing(Vec<MissingKitItemDto>),
    }

    let res = tokio::task::spawn_blocking(move || -> Result<KitCheckoutResult, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        if auth_user.role == "VIEWER" {
            return Err(ApiError::Forbidden(
                "Viewer rejimində dəst götürmək olmaz".to_string(),
            ));
        }
        if !req.user_id.is_empty() && req.user_id != auth_user.id {
            return Err(ApiError::Forbidden(
                "Başqa istifadəçinin adından dəst götürə bilməzsiniz!".to_string(),
            ));
        }

        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let kit: Option<(String, String)> = tx
            .query_row(
                "SELECT id, name FROM kits WHERE id = ?1",
                params![req.kit_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (kit_id, kit_name) =
            kit.ok_or_else(|| ApiError::NotFound("Dəst tapılmadı".to_string()))?;

        let kit_items: Vec<(String, i64)> = {
            let mut s = tx.prepare("SELECT model_name, quantity FROM kit_items WHERE kit_id = ?1")?;
            let rows = s
                .query_map(params![kit_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        let mut missing_items = Vec::new();
        let mut selected_units = Vec::new();

        for (model, qty) in &kit_items {
            let mut u_stmt = tx.prepare(
                "SELECT * FROM items WHERE name = ?1 AND status = 'available' ORDER BY unit_number ASC LIMIT ?2",
            )?;
            let found = u_stmt
                .query_map(params![model, qty], map_item_row)?
                .collect::<Result<Vec<_>, _>>()?;
            if (found.len() as i64) < *qty {
                missing_items.push(MissingKitItemDto {
                    model: model.clone(),
                    needed: *qty,
                    available: found.len() as i64,
                });
            } else {
                selected_units.extend(found);
            }
        }

        if !missing_items.is_empty() {
            return Ok(KitCheckoutResult::Missing(missing_items));
        }

        let count = selected_units.len();
        let last_by = format!("{} ({})", auth_user.name, kit_name);
        let hist_note = format!("Dəst ilə götürüldü: {}", kit_name);
        for unit in &selected_units {
            tx.execute(
                "UPDATE items
                 SET status = 'in_use',
                     current_holder_id = ?1,
                     active_kit_id = ?2,
                     active_kit_name = ?3,
                     last_action_date = ?4,
                     last_action_by = ?5
                 WHERE code = ?6",
                params![auth_user.id, kit_id, kit_name, now, last_by, unit.code],
            )?;
            tx.execute(
                "INSERT INTO history (id, action, item_code, item_name, unit_number, user_id, user_name, note, timestamp)
                 VALUES (?1, 'kit_checkout', ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    unit.code,
                    unit.name,
                    unit.unit_number,
                    auth_user.id,
                    auth_user.name,
                    hist_note,
                    now
                ],
            )?;
        }

        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(KitCheckoutResult::Ok { kit_name, count })
    })
    .await
    .map_err(ApiError::db)??;

    match res {
        KitCheckoutResult::Missing(missing) => {
            let missing_text = missing
                .iter()
                .map(|m| format!("{} (lazım: {}, anbarda: {})", m.model, m.needed, m.available))
                .collect::<Vec<_>>()
                .join(", ");
            Ok((
                StatusCode::CONFLICT,
                Json(json!({
                    "success": false,
                    "missing": missing,
                    "message": format!("Dəst natamamdır! Çatışmayan avadanlıqlar: {}", missing_text)
                })),
            )
                .into_response())
        }
        KitCheckoutResult::Ok { kit_name, count } => {
            ctx.trigger_cloud_sync(false);
            Ok(Json(ApiOk {
                success: true,
                message: format!(
                    "'{}' üzrə {} ədəd avadanlıq 1 toxunuşla adınıza keçirildi!",
                    kit_name, count
                ),
                count: None,
                kit_id: None,
                codes: None,
                deleted_id: None,
                units_count: Some(count),
            })
            .into_response())
        }
    }
}

pub async fn action_kit_return(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<KitReturnReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let (kit_name, count, studio_name) =
        tokio::task::spawn_blocking(move || -> Result<(String, usize, String), ApiError> {
            let mut conn = ctx_clone.open_conn()?;
            let auth_user = require_auth(&conn, &headers)?;
            let now = now_iso();
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;

            let kit_name: Option<String> = tx
                .query_row("SELECT name FROM kits WHERE id = ?1", params![req.kit_id], |r| {
                    r.get(0)
                })
                .optional()?;
            let kit_name = kit_name.ok_or_else(|| ApiError::NotFound("Dəst tapılmadı".to_string()))?;

            let studio_id = if req.studio_id.trim().is_empty() {
                "s1".to_string()
            } else {
                req.studio_id
            };
            let studio_name = fetch_studio_name(&tx, &studio_id)?;

            let mut rows: Vec<ItemRow> = {
                let mut s = tx.prepare(
                    "SELECT * FROM items WHERE active_kit_id = ?1 AND current_holder_id = ?2 AND status = 'in_use'",
                )?;
                let r = s
                    .query_map(params![req.kit_id, auth_user.id], map_item_row)?
                    .collect::<Result<Vec<_>, _>>()?;
                r
            };

            if rows.is_empty() && auth_user.role == "ADMIN" {
                let mut s = tx.prepare(
                    "SELECT * FROM items WHERE active_kit_id = ?1 AND status = 'in_use'",
                )?;
                rows = s
                    .query_map(params![req.kit_id], map_item_row)?
                    .collect::<Result<Vec<_>, _>>()?;
            }

            if rows.is_empty() {
                let like_pattern = format!("%({})%", kit_name);
                let mut s = tx.prepare(
                    "SELECT * FROM items WHERE current_holder_id = ?1 AND status = 'in_use' AND last_action_by LIKE ?2",
                )?;
                rows = s
                    .query_map(params![auth_user.id, like_pattern], map_item_row)?
                    .collect::<Result<Vec<_>, _>>()?;
            }

            if rows.is_empty() {
                return Err(ApiError::NotFound(
                    "Bu dəst üzrə üzərinizdə aktiv avadanlıq tapılmadı".to_string(),
                ));
            }

            let last_by = format!("{} ({} dəsti qaytarıldı)", auth_user.name, kit_name);
            let hist_note = if req.note.trim().is_empty() {
                format!("Dəst olaraq qaytarıldı: {}", kit_name)
            } else {
                req.note
            };
            let count = rows.len();

            for item in &rows {
                tx.execute(
                    "UPDATE items
                     SET status = 'available',
                         current_holder_id = NULL,
                         active_kit_id = NULL,
                         active_kit_name = NULL,
                         current_location = ?1,
                         last_action_date = ?2,
                         last_action_by = ?3
                     WHERE code = ?4",
                    params![studio_id, now, last_by, item.code],
                )?;
                tx.execute(
                    "INSERT INTO history (id, action, item_code, item_name, unit_number, user_id, user_name, studio_name, note, timestamp)
                     VALUES (?1, 'kit_return', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        uuid::Uuid::new_v4().to_string(),
                        item.code,
                        item.name,
                        item.unit_number,
                        auth_user.id,
                        auth_user.name,
                        studio_name,
                        hist_note,
                        now
                    ],
                )?;
            }

            tx.commit()?;
            checkpoint_wal(&conn);
            Ok((kit_name, count, studio_name))
        })
        .await
        .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(ApiOk {
        success: true,
        message: format!(
            "'{}' dəsti ({} ədəd) bir dəfəlik {} məkanına qaytarıldı!",
            kit_name, count, studio_name
        ),
        count: Some(count),
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn report_damage(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<ApiOk>, ApiError> {
    let mut item_code = String::new();
    let mut severity = String::new();
    let mut description = String::new();
    let mut photo_bytes: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?
    {
        let fname_field = field.name().unwrap_or("").to_string();
        match fname_field.as_str() {
            "item_code" => {
                item_code = field.text().await.map_err(|e| ApiError::BadRequest(e.to_string()))?;
            }
            "severity" => {
                severity = field.text().await.map_err(|e| ApiError::BadRequest(e.to_string()))?;
            }
            "description" => {
                description = field.text().await.map_err(|e| ApiError::BadRequest(e.to_string()))?;
            }
            "photo" | "file" => {
                let orig = field.file_name().unwrap_or("").to_string();
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?
                    .to_vec();
                if !data.is_empty() && photo_bytes.is_none() {
                    photo_bytes = Some((orig, data));
                }
            }
            _ => {}
        }
    }

    if item_code.trim().is_empty() {
        return Err(ApiError::BadRequest("item_code tələb olunur".to_string()));
    }

    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;

        let item = tx
            .query_row(
                "SELECT * FROM items WHERE code = ?1",
                params![item_code],
                map_item_row,
            )
            .optional()?
            .ok_or_else(|| ApiError::NotFound("Avadanlıq tapılmadı".to_string()))?;

        let mut photo_url: Option<String> = None;
        if let Some((orig, bytes)) = photo_bytes {
            let ext = std::path::Path::new(&orig)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| format!(".{}", e.to_ascii_lowercase()))
                .filter(|e| [".jpg", ".jpeg", ".png", ".webp", ".gif", ".heic"].contains(&e.as_str()))
                .unwrap_or_else(|| ".jpg".to_string());
            let unique_fn = format!("dmg_{}{}", &uuid::Uuid::new_v4().simple().to_string()[..10], ext);
            let dest = ctx_clone.uploads_dir.join(&unique_fn);
            std::fs::write(&dest, bytes).map_err(ApiError::db)?;
            photo_url = Some(format!("/uploads/{}", unique_fn));
        }

        let holder_name = match &item.current_holder_id {
            Some(hid) => fetch_user_name(&tx, hid)?.unwrap_or_else(|| "Bazada".to_string()),
            None => "Bazada".to_string(),
        };

        tx.execute(
            "INSERT INTO damages (
                id, item_code, item_name, unit_number,
                reported_by_id, reported_by_name,
                responsible_user_id, responsible_user_name,
                severity, description, photo_url, created_at, resolved
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0)",
            params![
                uuid::Uuid::new_v4().to_string(),
                item.code,
                item.name,
                item.unit_number,
                auth_user.id,
                auth_user.name,
                item.current_holder_id,
                holder_name,
                severity,
                description,
                photo_url,
                now
            ],
        )?;

        let new_cond = if severity.to_lowercase().contains("sınıq") {
            "broken"
        } else {
            "minor_defect"
        };
        tx.execute(
            "UPDATE items SET condition = ?1 WHERE code = ?2",
            params![new_cond, item.code],
        )?;

        let hist_note = format!("{}: {}", severity, description);
        tx.execute(
            "INSERT INTO history (id, action, item_code, item_name, unit_number, user_id, user_name, note, timestamp)
             VALUES (?1, 'damage_report', ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                uuid::Uuid::new_v4().to_string(),
                item.code,
                item.name,
                item.unit_number,
                auth_user.id,
                auth_user.name,
                hist_note,
                now
            ],
        )?;

        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg("Zədə aktı rəsmi olaraq qeydə alındı".to_string()))
}

pub async fn action_resolve_damage(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<ResolveDamageReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let item_name = tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;

        let dmg: Option<(String, String, Option<i64>)> = tx
            .query_row(
                "SELECT item_code, item_name, unit_number FROM damages WHERE id = ?1",
                params![req.damage_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (item_code, item_name, unit_number) =
            dmg.ok_or_else(|| ApiError::NotFound("Zədə qeydi tapılmadı".to_string()))?;

        let note = if req.note.trim().is_empty() {
            "Təmir olundu və saz vəziyyətə gətirildi".to_string()
        } else {
            req.note
        };
        tx.execute(
            "UPDATE damages SET resolved = 1, resolved_at = ?1, resolved_by = ?2, resolve_note = ?3 WHERE id = ?4",
            params![now, auth_user.name, note, req.damage_id],
        )?;

        let unresolved_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM damages WHERE item_code = ?1 AND resolved = 0 AND id != ?2",
            params![item_code, req.damage_id],
            |r| r.get(0),
        )?;
        if unresolved_count == 0 {
            tx.execute(
                "UPDATE items SET condition = 'good', status = CASE WHEN status = 'damaged' THEN 'available' ELSE status END WHERE code = ?1",
                params![item_code],
            )?;
        }

        let hist_note = format!("Zədə həll edildi: {}", note);
        tx.execute(
            "INSERT INTO history (id, action, item_code, item_name, unit_number, user_id, user_name, note, timestamp)
             VALUES (?1, 'damage_resolved', ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                uuid::Uuid::new_v4().to_string(),
                item_code,
                item_name,
                unit_number,
                auth_user.id,
                auth_user.name,
                hist_note,
                now
            ],
        )?;

        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(item_name)
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg(format!(
        "{} üzrə zədə həll edildi kimi qeyd olundu",
        item_name
    )))
}

pub async fn delete_damage_record(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(damage_id): Path<String>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let resolved: Option<i64> = tx
            .query_row(
                "SELECT COALESCE(resolved, 0) FROM damages WHERE id = ?1",
                params![damage_id],
                |r| r.get(0),
            )
            .optional()?;
        let resolved = resolved.ok_or_else(|| ApiError::NotFound("Qeyd tapılmadı".to_string()))?;
        if resolved == 0 {
            return Err(ApiError::BadRequest(
                "Yalnız təmir olunmuş (həll edilmiş) qeydləri tarixçədən silmək olar".to_string(),
            ));
        }
        tx.execute("DELETE FROM damages WHERE id = ?1", params![damage_id])?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg("Təmir qeydi tarixçədən silindi".to_string()))
}

pub async fn clear_resolved_damages(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let cnt = tokio::task::spawn_blocking(move || -> Result<usize, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let cnt: usize = tx.query_row(
            "SELECT COUNT(*) FROM damages WHERE resolved = 1",
            [],
            |r| r.get::<_, i64>(0),
        )? as usize;
        tx.execute("DELETE FROM damages WHERE resolved = 1", [])?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(cnt)
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(ApiOk {
        success: true,
        message: format!("{} ədəd təmir olunmuş qeyd tarixçədən təmizləndi", cnt),
        count: Some(cnt),
        kit_id: None,
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn admin_create_kit(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<CreateKitReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let (kit_id, kit_name) = tokio::task::spawn_blocking(move || -> Result<(String, String), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let admin = require_admin(&conn, &headers)?;
        let now = now_iso();
        let kit_id = format!("kit_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
        let icon = if req.icon.trim().is_empty() {
            "🎒".to_string()
        } else {
            req.icon
        };
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO kits (id, name, description, icon, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![kit_id, req.name, req.description, icon, admin.id, now],
        )?;
        for item in &req.items {
            tx.execute(
                "INSERT INTO kit_items (kit_id, category, model_name, quantity) VALUES (?1, ?2, ?3, ?4)",
                params![kit_id, item.category, item.model_name, item.quantity.max(1)],
            )?;
        }
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok((kit_id, req.name))
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(ApiOk {
        success: true,
        message: format!("'{}' dəsti uğurla yaradıldı", kit_name),
        count: None,
        kit_id: Some(kit_id),
        codes: None,
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn kit_add_items(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(kit_id): Path<String>,
    Json(req): Json<KitAddItemsReq>,
) -> Result<Json<ApiOk>, ApiError> {
    if req.items.is_empty() {
        return Err(ApiError::BadRequest(
            "Əlavə ediləcək avadanlıq seçilməyib".to_string(),
        ));
    }
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let kit_name = tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        if auth_user.role == "VIEWER" {
            return Err(ApiError::Forbidden(
                "Viewer rejimində dəstə əlavə etmək olmaz".to_string(),
            ));
        }

        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let kit_name: Option<String> = tx
            .query_row("SELECT name FROM kits WHERE id = ?1", params![kit_id], |r| r.get(0))
            .optional()?;
        let kit_name = kit_name.ok_or_else(|| ApiError::NotFound("Dəst tapılmadı".to_string()))?;

        for item in &req.items {
            let qty = item.quantity.max(1);
            let existing: Option<i64> = tx
                .query_row(
                    "SELECT id FROM kit_items WHERE kit_id = ?1 AND model_name = ?2",
                    params![kit_id, item.model_name],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(eid) = existing {
                tx.execute(
                    "UPDATE kit_items SET quantity = quantity + ?1 WHERE id = ?2",
                    params![qty, eid],
                )?;
            } else {
                tx.execute(
                    "INSERT INTO kit_items (kit_id, category, model_name, quantity) VALUES (?1, ?2, ?3, ?4)",
                    params![kit_id, item.category, item.model_name, qty],
                )?;
            }
        }
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(kit_name)
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg(format!(
        "Avadanlıqlar '{}' dəstinə əlavə edildi!",
        kit_name
    )))
}

pub async fn kit_remove_item(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(kit_id): Path<String>,
    Json(req): Json<KitRemoveItemReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let model = req.model_name.clone();
    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let auth_user = require_auth(&conn, &headers)?;
        if auth_user.role == "VIEWER" {
            return Err(ApiError::Forbidden(
                "Viewer rejimində dəstdən silmək olmaz".to_string(),
            ));
        }
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM kit_items WHERE kit_id = ?1 AND model_name = ?2",
            params![kit_id, req.model_name],
        )?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg(format!("'{}' dəstdən çıxarıldı", model)))
}

pub async fn admin_delete_kit(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(kit_id): Path<String>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute("DELETE FROM kit_items WHERE kit_id = ?1", params![kit_id])?;
        tx.execute("DELETE FROM kits WHERE id = ?1", params![kit_id])?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg("Dəst silindi".to_string()))
}

pub async fn admin_create_items(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<CreateItemReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let (count, name, created_codes) =
        tokio::task::spawn_blocking(move || -> Result<(i64, String, Vec<String>), ApiError> {
            let mut conn = ctx_clone.open_conn()?;
            let _admin = require_admin(&conn, &headers)?;
            let now = now_iso();
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;

            let max_unit: i64 = tx.query_row(
                "SELECT COALESCE(MAX(unit_number), 0) FROM items WHERE category = ?1 AND name = ?2",
                params![req.category, req.name],
                |r| r.get(0),
            )?;
            let mut unit_num = max_unit;
            let count = req.count.max(1);
            let mut created_codes = Vec::with_capacity(count as usize);

            for _ in 0..count {
                unit_num += 1;
                let mut item_code = format!("{}-{:02}", req.code_prefix, unit_num);
                while tx
                    .query_row(
                        "SELECT 1 FROM items WHERE code = ?1",
                        params![item_code],
                        |r| r.get::<_, i64>(0),
                    )
                    .optional()?
                    .is_some()
                {
                    unit_num += 1;
                    item_code = format!("{}-{:02}", req.code_prefix, unit_num);
                }
                let item_id = format!("item_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                let home = if req.home_location.trim().is_empty() {
                    "s1".to_string()
                } else {
                    req.home_location.clone()
                };
                tx.execute(
                    "INSERT INTO items (
                        id, code, category, name, unit_number, total_units,
                        home_location, current_location, is_stationary, current_holder_id,
                        status, condition, note, last_action_date, last_action_by
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, 'available', 'good', ?10, ?11, 'Admin')",
                    params![
                        item_id,
                        item_code,
                        req.category,
                        req.name,
                        unit_num,
                        unit_num,
                        home,
                        home,
                        if req.is_stationary { 1 } else { 0 },
                        req.note,
                        now
                    ],
                )?;
                created_codes.push(item_code);
            }

            tx.commit()?;
            checkpoint_wal(&conn);
            Ok((count, req.name, created_codes))
        })
        .await
        .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(Json(ApiOk {
        success: true,
        message: format!("{} ədəd '{}' bazaya əlavə edildi", count, name),
        count: None,
        kit_id: None,
        codes: Some(created_codes),
        deleted_id: None,
        units_count: None,
    }))
}

pub async fn admin_update_item_status(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(req): Json<UpdateItemStatusReq>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let (name, status) = tokio::task::spawn_blocking(move || -> Result<(String, String), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;
        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let item = tx
            .query_row(
                "SELECT * FROM items WHERE code = ?1",
                params![req.item_code],
                map_item_row,
            )
            .optional()?
            .ok_or_else(|| ApiError::NotFound("Avadanlıq tapılmadı".to_string()))?;

        let clear_holder = matches!(req.status.as_str(), "available" | "maintenance" | "retired");
        let new_holder = if clear_holder {
            None
        } else {
            item.current_holder_id.clone()
        };
        let new_cond = if req.condition.trim().is_empty() {
            item.condition.clone()
        } else {
            req.condition.clone()
        };

        tx.execute(
            "UPDATE items SET status = ?1, condition = ?2, current_holder_id = ?3, last_action_date = ?4, last_action_by = 'Admin' WHERE code = ?5",
            params![req.status, new_cond, new_holder, now, req.item_code],
        )?;
        let note = format!("Status dəyişdirildi: {} ({})", req.status, req.note);
        tx.execute(
            "INSERT INTO history (id, action, item_code, item_name, unit_number, user_name, note, timestamp)
             VALUES (?1, 'status_change', ?2, ?3, ?4, 'Admin', ?5, ?6)",
            params![
                uuid::Uuid::new_v4().to_string(),
                item.code,
                item.name,
                item.unit_number,
                note,
                now
            ],
        )?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok((item.name, req.status))
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg(format!("{} statusu yeniləndi: {}", name, status)))
}

#[derive(Deserialize)]
pub struct DeleteItemQuery {
    #[serde(default)]
    pub user_id: Option<String>,
}

pub async fn admin_delete_item(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(item_code): Path<String>,
    Query(_q): Query<DeleteItemQuery>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    let msg = tokio::task::spawn_blocking(move || -> Result<String, ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let admin = require_admin(&conn, &headers)?;
        let now = now_iso();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let item = tx
            .query_row(
                "SELECT * FROM items WHERE code = ?1 OR id = ?1",
                params![item_code],
                map_item_row,
            )
            .optional()?
            .ok_or_else(|| ApiError::NotFound("Avadanlıq tapılmadı".to_string()))?;

        tx.execute("DELETE FROM damages WHERE item_code = ?1", params![item.code])?;
        tx.execute(
            "INSERT INTO history (id, action, item_code, item_name, unit_number, user_name, note, timestamp)
             VALUES (?1, 'delete_item', ?2, ?3, ?4, ?5, 'Avadanlıq bazadan silindi', ?6)",
            params![
                uuid::Uuid::new_v4().to_string(),
                item.code,
                item.name,
                item.unit_number,
                admin.name,
                now
            ],
        )?;
        tx.execute("DELETE FROM items WHERE id = ?1", params![item.id])?;
        let remaining: i64 = tx.query_row(
            "SELECT COUNT(*) FROM items WHERE category = ?1 AND name = ?2",
            params![item.category, item.name],
            |r| r.get(0),
        )?;
        if remaining == 0 {
            tx.execute(
                "DELETE FROM kit_items WHERE category = ?1 AND model_name = ?2",
                params![item.category, item.name],
            )?;
        }
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(format!(
            "'{}' ({}) bazadan tamamilə silindi",
            item.name, item.code
        ))
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg(msg))
}

pub async fn admin_get_item_history(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(item_code): Path<String>,
) -> Result<Json<ItemHistoryResponse>, ApiError> {
    let ctx_clone = ctx.clone();
    let code_clone = item_code.clone();

    let rows = tokio::task::spawn_blocking(move || -> Result<Vec<HistoryDto>, ApiError> {
        let conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;
        let mut s = conn.prepare(
            "SELECT * FROM history WHERE item_code = ?1 ORDER BY timestamp DESC LIMIT 100",
        )?;
        let rows = s
            .query_map(params![code_clone], map_history_dto)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
    .await
    .map_err(ApiError::db)??;

    Ok(Json(ItemHistoryResponse {
        success: true,
        item_code,
        history: rows,
    }))
}

pub async fn admin_delete_history_entry(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(history_id): Path<String>,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute("DELETE FROM history WHERE id = ?1", params![history_id])?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg("Tarixçə qeydi silindi".to_string()))
}

pub async fn admin_clear_damage_history_logs(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<ApiOk>, ApiError> {
    let _guard = ctx.db_lock.lock().await;
    let ctx_clone = ctx.clone();

    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let mut conn = ctx_clone.open_conn()?;
        let _admin = require_admin(&conn, &headers)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM history WHERE action IN ('damage_report', 'damage_resolved')",
            [],
        )?;
        tx.commit()?;
        checkpoint_wal(&conn);
        Ok(())
    })
    .await
    .map_err(ApiError::db)??;

    ctx.trigger_cloud_sync(false);
    Ok(ok_msg("Təmir / zədə tarixçə qeydləri təmizləndi".to_string()))
}
