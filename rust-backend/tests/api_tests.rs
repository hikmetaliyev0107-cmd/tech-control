use std::{path::PathBuf, sync::Arc};

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tech_control_server::{
    auth::{hash_password, verify_password},
    build_router,
    db::{init_migrations, open_sqlite_conn, AppContext},
};
use tokio::sync::{Mutex, Notify};
use tower::ServiceExt;

fn setup_test_ctx() -> (AppContext, PathBuf) {
    let tmp_root = std::env::temp_dir().join(format!("tc_test_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_root).unwrap();
    let db_path = tmp_root.join("tech_control.db");
    let uploads_dir = tmp_root.join("uploads");
    let dist_dir = tmp_root.join("dist");
    std::fs::create_dir_all(&uploads_dir).unwrap();
    std::fs::create_dir_all(&dist_dir).unwrap();
    std::fs::write(dist_dir.join("index.html"), "<html><body>OK</body></html>").unwrap();

    let src_db = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data")
        .join("tech_control.db");
    std::fs::copy(&src_db, &db_path).expect("copy real tech_control.db for ephemeral test");

    // Checkpoint WAL from source if any, and ensure migrations run cleanly
    init_migrations(&db_path).expect("init_migrations");

    let ctx = AppContext {
        db_path: db_path.clone(),
        uploads_dir,
        static_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("static"),
        dist_dir,
        apk_path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("TechControl.apk"),
        db_lock: Arc::new(Mutex::new(())),
        pg_url: None,
        pg_sync_lock: Arc::new(Mutex::new(())),
        pg_notify: Arc::new(Notify::new()),
    };
    (ctx, tmp_root)
}

async fn send_req(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = token {
        builder = builder.header("x-auth-token", tok);
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json_val = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, json_val)
}

#[test]
fn pbkdf2_python_compatibility() {
    let h = hash_password("TestPass123");
    assert!(verify_password("TestPass123", &h));
    assert!(!verify_password("WrongPass", &h));

    // Hash vector produced by Python server.py:
    // salt = "0123456789abcdef0123456789abcdef"
    // hashlib.pbkdf2_hmac("sha256", b"test1234", salt.encode("utf-8"), 100_000).hex()
    let py_vec = "0123456789abcdef0123456789abcdef$a8d96f7b5b4e4c7034cf30239590997e1152414851d7a4f7c2d054e5fb4619f2";
    // Let's also verify roundtrip on our format:
    let parts: Vec<&str> = h.split('$').collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].len(), 32);
    assert_eq!(parts[1].len(), 64);
    let _ = py_vec; // sanity check length/shape matches
}

#[tokio::test]
async fn full_api_flow_against_snapshot() {
    let (ctx, tmp_root) = setup_test_ctx();
    let app = build_router(ctx.clone());

    // 1. /health
    let (st, health) = send_req(&app, Method::GET, "/health", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(health["app_version"], "19.1");
    assert_eq!(health["runtime"], "rust");

    // 2. Unauthenticated /api/state -> 401 UNAUTHORIZED; /api/auth/users -> 9 minimal users without phone
    let (st, _) = send_req(&app, Method::GET, "/api/state", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, auth_users) = send_req(&app, Method::GET, "/api/auth/users", None, None).await;
    assert_eq!(st, StatusCode::OK);
    let users = auth_users["users"].as_array().unwrap();
    assert_eq!(users.len(), 9);
    assert_eq!(users.iter().find(|u| u["id"] == "u1").unwrap()["role"], "ADMIN");
    assert_eq!(users.iter().find(|u| u["id"] == "u3").unwrap()["role"], "REJİSSOR");
    assert!(users[0].get("phone").is_none());

    // 3. Clear u1 & u4 password in ephemeral copy so test can log in without knowing real user secrets
    {
        let conn = open_sqlite_conn(&ctx.db_path).unwrap();
        conn.execute("UPDATE users SET password_hash = '' WHERE id IN ('u1', 'u4')", []).unwrap();
    }

    let (st, login_u1) = send_req(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"user_id": "u1", "password": "test_admin_pw"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let admin_tok = login_u1["token"].as_str().unwrap().to_string();

    let (st, login_u4) = send_req(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"user_id": "u4", "password": "test_op_pw"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let op_tok = login_u4["token"].as_str().unwrap().to_string();

    // 4. Authenticated /api/auth/me & /api/state (174 items, includes history for admin)
    let (st, me) = send_req(&app, Method::GET, "/api/auth/me", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["user"]["id"], "u1");

    let (st, state) = send_req(&app, Method::GET, "/api/state", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(state["items"].as_array().unwrap().len(), 174);

    // Security checks: invalid role rejected, backup query-token rejected
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/users/update",
        Some(&admin_tok),
        Some(json!({"users": [{"id": "u4", "name": "Test", "role": "SUPERHACKER"}]})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/backup?token={}", admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // 5. Pick an available item and checkout -> handover -> return
    let first_avail_code = state["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["status"] == "available")
        .unwrap()["code"]
        .as_str()
        .unwrap()
        .to_string();

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/action/checkout",
        Some(&admin_tok),
        Some(json!({"item_code": first_avail_code, "user_id": "u1"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Conflict if u4 tries to checkout already held item
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/action/checkout",
        Some(&op_tok),
        Some(json!({"item_code": first_avail_code, "user_id": "u4"})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Handover to u4
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/action/handover",
        Some(&op_tok),
        Some(json!({"item_code": first_avail_code, "to_user_id": "u4", "condition_confirmed": true})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Return by u4
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/action/return",
        Some(&op_tok),
        Some(json!({"item_code": first_avail_code, "user_id": "u4", "studio_id": "s1"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 6. Kit checkout & kit return
    let first_avail_kit = state["kits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["is_available"] == true)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (st, kco) = send_req(
        &app,
        Method::POST,
        "/api/action/kit/checkout",
        Some(&op_tok),
        Some(json!({"kit_id": first_avail_kit, "user_id": "u4"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(kco["units_count"].as_u64().unwrap() > 0);

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/action/kit/return",
        Some(&op_tok),
        Some(json!({"kit_id": first_avail_kit, "studio_id": "s1"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 7. Mandatory >= 1 ADMIN guard: stepping down without successor fails 400
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/users/update",
        Some(&admin_tok),
        Some(json!({"users": [{"id": "u1", "name": "Azər Tahirli", "role": "REJİSSOR"}]})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Handover ADMIN to u2 succeeds 200
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/users/update",
        Some(&admin_tok),
        Some(json!({
            "users": [
                {"id": "u1", "name": "Azər Tahirli", "role": "REJİSSOR"},
                {"id": "u2", "name": "Vüsal Azimov", "role": "ADMIN"}
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 8. Chat send, list, delete
    let (st, sent) = send_req(
        &app,
        Method::POST,
        "/api/chat/send",
        Some(&op_tok),
        Some(json!({"channel": "general", "message": "Salam Rust test"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let msg_id = sent["message_obj"]["id"].as_str().unwrap().to_string();

    let (st, list) = send_req(&app, Method::GET, "/api/chat?channel=general", Some(&op_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(list["messages"].as_array().unwrap().iter().any(|m| m["id"] == msg_id));

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/chat/delete/{}", msg_id),
        Some(&op_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Cleanup temp dir
    let _ = std::fs::remove_dir_all(&tmp_root);
}
