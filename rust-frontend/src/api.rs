use std::collections::HashMap;

use leptos::prelude::*;
use serde::{de::DeserializeOwned, Serialize};
use tech_control_shared::{AppStateDto, ChatListResponse, LoginUsersResponse, UserDto};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{FormData, Headers, Request, RequestInit, RequestMode, Response};

use crate::bridge::{ls_get, ls_remove, ls_set, tc_get_api_base};
use crate::state::{ActiveSheet, AppStore};

pub fn api_url(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    if path.starts_with("http://") || path.starts_with("https://") {
        return path.to_string();
    }
    format!("{}{}", tc_get_api_base(), path)
}

pub fn media_url(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    if path.starts_with("http://")
        || path.starts_with("https://")
        || path.starts_with("data:")
        || path.starts_with("blob:")
    {
        return path.to_string();
    }
    if path.starts_with("/uploads/") {
        format!("{}{}", tc_get_api_base(), path)
    } else {
        path.to_string()
    }
}

pub fn get_auth_token(store: &AppStore) -> String {
    store
        .auth_token
        .get_untracked()
        .filter(|s| !s.is_empty())
        .or_else(|| ls_get("tc_token"))
        .unwrap_or_default()
}

pub fn save_session(store: &AppStore, token: &str, user: &UserDto) {
    ls_set("tc_token", token);
    if let Ok(json_str) = serde_json::to_string(user) {
        ls_set("tc_user", &json_str);
    }
    store.auth_token.set(Some(token.to_string()));
    store.current_user.set(Some(user.clone()));
}

pub fn force_relogin(store: &AppStore, msg: Option<&str>) {
    ls_remove("tc_token");
    ls_remove("tc_user");
    store.auth_token.set(None);
    store.current_user.set(None);
    store.active_sheet.set(ActiveSheet::None);
    if let Some(m) = msg {
        store.show_toast(m, "warn");
    }
}

async fn raw_fetch(
    url: &str,
    method: &str,
    body: Option<JsValue>,
    content_type_json: bool,
    token: Option<&str>,
) -> Result<(u16, String), String> {
    let headers = Headers::new().map_err(|_| "Headers error".to_string())?;
    if content_type_json {
        let _ = headers.set("Content-Type", "application/json");
    }
    if let Some(t) = token.filter(|s| !s.is_empty()) {
        let _ = headers.set("X-Auth-Token", t);
    }

    let opts = RequestInit::new();
    opts.set_method(method);
    opts.set_mode(RequestMode::Cors);
    opts.set_headers(&headers);
    if let Some(b) = body {
        opts.set_body(&b);
    }

    let req = Request::new_with_str_and_init(&api_url(url), &opts)
        .map_err(|_| "Request creation failed".to_string())?;
    let window = web_sys::window().ok_or_else(|| "No window".to_string())?;
    let resp_val = JsFuture::from(window.fetch_with_request(&req))
        .await
        .map_err(|_| "Serverlə əlaqə kəsildi".to_string())?;
    let resp: Response = resp_val
        .dyn_into()
        .map_err(|_| "Invalid Response".to_string())?;
    let status = resp.status();
    let text_promise = resp.text().map_err(|_| "Response text failed".to_string())?;
    let text_val = JsFuture::from(text_promise)
        .await
        .map_err(|_| "Failed reading response body".to_string())?;
    let body_str = text_val.as_string().unwrap_or_default();
    Ok((status, body_str))
}

fn extract_error_msg(body: &str, fallback: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(d) = v.get("detail").and_then(|x| x.as_str()) {
            if !d.is_empty() {
                return d.to_string();
            }
        }
        if let Some(m) = v.get("message").and_then(|x| x.as_str()) {
            if !m.is_empty() {
                return m.to_string();
            }
        }
    }
    fallback.to_string()
}

pub async fn api_get<T: DeserializeOwned>(store: &AppStore, url: &str) -> Result<T, String> {
    let tok = get_auth_token(store);
    let (status, body) = raw_fetch(url, "GET", None, false, Some(&tok)).await?;
    if status == 401 && !url.starts_with("/api/auth/login") {
        force_relogin(store, Some("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun"));
        return Err("Sessiya bitdi".to_string());
    }
    if !(200..300).contains(&status) {
        return Err(extract_error_msg(&body, "Xəta baş verdi"));
    }
    serde_json::from_str::<T>(&body).map_err(|e| format!("JSON xətası: {}", e))
}

pub async fn api_post_json<Req: Serialize, Resp: DeserializeOwned>(
    store: &AppStore,
    url: &str,
    payload: &Req,
) -> Result<Resp, String> {
    let body_str = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let tok = get_auth_token(store);
    let (status, resp_body) = raw_fetch(
        url,
        "POST",
        Some(JsValue::from_str(&body_str)),
        true,
        Some(&tok),
    )
    .await?;
    if status == 401 && !url.starts_with("/api/auth/login") {
        force_relogin(store, Some("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun"));
        return Err("Sessiya bitdi".to_string());
    }
    if !(200..300).contains(&status) {
        return Err(extract_error_msg(&resp_body, "Xəta baş verdi"));
    }
    serde_json::from_str::<Resp>(&resp_body).map_err(|e| format!("JSON xətası: {}", e))
}

pub async fn api_post_empty<Resp: DeserializeOwned>(
    store: &AppStore,
    url: &str,
) -> Result<Resp, String> {
    let tok = get_auth_token(store);
    let (status, resp_body) = raw_fetch(url, "POST", None, false, Some(&tok)).await?;
    if status == 401 {
        force_relogin(store, Some("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun"));
        return Err("Sessiya bitdi".to_string());
    }
    if !(200..300).contains(&status) {
        return Err(extract_error_msg(&resp_body, "Xəta baş verdi"));
    }
    serde_json::from_str::<Resp>(&resp_body).map_err(|e| format!("JSON xətası: {}", e))
}

pub async fn api_post_form<Resp: DeserializeOwned>(
    store: &AppStore,
    url: &str,
    form: &FormData,
) -> Result<Resp, String> {
    let tok = get_auth_token(store);
    let js_form: JsValue = form.clone().into();
    let (status, resp_body) = raw_fetch(url, "POST", Some(js_form), false, Some(&tok)).await?;
    if status == 401 {
        force_relogin(store, Some("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun"));
        return Err("Sessiya bitdi".to_string());
    }
    if !(200..300).contains(&status) {
        return Err(extract_error_msg(&resp_body, "Yükləmə xətası"));
    }
    serde_json::from_str::<Resp>(&resp_body).map_err(|e| format!("JSON xətası: {}", e))
}

fn compute_state_signature(st: &AppStateDto) -> String {
    let u_sig: String = st
        .users
        .iter()
        .map(|u| format!("{}:{}:{}:{}:{}", u.id, u.name, u.role, u.avatar, u.has_password))
        .collect::<Vec<_>>()
        .join("|");
    let i_sig: String = st
        .items
        .iter()
        .map(|i| {
            format!(
                "{}:{}:{}:{}:{}",
                i.code,
                i.status,
                i.current_holder_id.as_deref().unwrap_or(""),
                i.active_kit_id.as_deref().unwrap_or(""),
                i.condition
            )
        })
        .collect::<Vec<_>>()
        .join("|");
    let k_sig: String = st
        .kits
        .iter()
        .map(|k| format!("{}:{}:{}", k.id, k.items.len(), k.is_available))
        .collect::<Vec<_>>()
        .join("|");
    let h_top = st.history.first().map(|h| h.id.as_str()).unwrap_or("");
    let c_meta = st
        .chat_meta
        .as_ref()
        .map(|c| format!("{}:{}", c.total, c.latest_id))
        .unwrap_or_default();
    format!(
        "{}:{}:{}:{}:{}:{}::{}::{}::{}",
        st.stats.available,
        st.stats.in_use,
        st.stats.damaged,
        st.damages.len(),
        h_top,
        c_meta,
        k_sig,
        u_sig,
        i_sig
    )
}

pub async fn fetch_login_users(store: &AppStore) -> bool {
    let url = format!("/api/auth/users?t={}", crate::bridge::now_millis());
    match raw_fetch(&url, "GET", None, false, None).await {
        Ok((status, body)) if (200..300).contains(&status) => {
            if let Ok(resp) = serde_json::from_str::<LoginUsersResponse>(&body) {
                let users: Vec<UserDto> = resp
                    .users
                    .into_iter()
                    .map(|u| UserDto {
                        id: u.id,
                        name: u.name,
                        role: u.role,
                        phone: String::new(),
                        avatar: u.avatar,
                        created_at: String::new(),
                        has_password: u.has_password,
                    })
                    .collect();
                if !users.is_empty() && store.cached_users.get_untracked() != users {
                    if let Ok(ujson) = serde_json::to_string(&users) {
                        ls_set("tc_cached_users", &ujson);
                    }
                    store.cached_users.set(users);
                }
                return true;
            }
            false
        }
        _ => false,
    }
}

pub async fn fetch_app_state(store: &AppStore) -> bool {
    let tok = get_auth_token(store);
    if tok.is_empty() {
        return false;
    }
    let url = format!("/api/state?t={}", crate::bridge::now_millis());
    match raw_fetch(&url, "GET", None, false, Some(&tok)).await {
        Ok((401, _)) => {
            force_relogin(store, Some("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun"));
            false
        }
        Ok((status, body)) if (200..300).contains(&status) => {
            if let Ok(next_state) = serde_json::from_str::<AppStateDto>(&body) {
                let next_sig = compute_state_signature(&next_state);
                let changed = next_sig != store.last_sig.get_untracked();
                if !next_state.users.is_empty() && store.cached_users.get_untracked() != next_state.users {
                    if let Ok(ujson) = serde_json::to_string(&next_state.users) {
                        ls_set("tc_cached_users", &ujson);
                    }
                    store.cached_users.set(next_state.users.clone());
                }
                if let Some(cur) = store.current_user.get_untracked() {
                    if let Some(fresh_me) = next_state.users.iter().find(|u| u.id == cur.id) {
                        if &cur != fresh_me {
                            if let Ok(mjson) = serde_json::to_string(fresh_me) {
                                ls_set("tc_user", &mjson);
                            }
                            store.current_user.set(Some(fresh_me.clone()));
                        }
                    }
                }
                if changed || store.app_state.get_untracked().items.is_empty() {
                    store.last_sig.set(next_sig);
                    store.app_state.set(next_state);
                }
                return changed;
            }
            false
        }
        _ => false,
    }
}

pub async fn load_chat_messages(store: &AppStore, scroll_to_bottom: bool) {
    if store.current_user.get_untracked().is_none() {
        return;
    }
    let ch = store.chat_channel.get_untracked();
    let encoded: String = js_sys::encode_uri_component(&ch).into();
    let url = format!("/api/chat?channel={}&limit=80", encoded);
    if let Ok(data) = api_get::<ChatListResponse>(store, &url).await {
        let msgs = data.messages;
        let new_last_id = msgs.last().map(|m| m.id.clone()).unwrap_or_default();
        let cur_msgs = store.chat_messages.get_untracked();
        let prev_last_id = cur_msgs.last().map(|m| m.id.clone()).unwrap_or_default();
        let changed = msgs.len() != cur_msgs.len() || prev_last_id != new_last_id;

        if store.chat_channels_meta.get_untracked() != data.channels_meta {
            store.chat_channels_meta.set(data.channels_meta);
        }
        if changed || scroll_to_bottom {
            store.chat_messages.set(msgs);
            crate::bridge::tc_scroll_to_bottom("chat-messages-box");
        }
        mark_channel_seen(store, &ch, &new_last_id);
    }
}

pub fn mark_channel_seen(store: &AppStore, channel: &str, last_id: &str) {
    let mut map: HashMap<String, String> = store.seen_map.get_untracked();
    if !last_id.is_empty() {
        map.insert(channel.to_string(), last_id.to_string());
    }
    if let Some(cm) = store.app_state.get_untracked().chat_meta {
        if !cm.latest_id.is_empty() {
            map.insert("__global_latest".to_string(), cm.latest_id);
        }
    }
    if let Ok(json_str) = serde_json::to_string(&map) {
        ls_set("tc_chat_seen_map", &json_str);
    }
    store.seen_map.set(map);
}

pub fn open_backup_download(store: &AppStore) {
    let store = *store;
    let tok = get_auth_token(&store);
    if tok.is_empty() {
        store.show_toast("Əvvəlcə daxil olun", "warn");
        return;
    }
    store.show_toast("Baza nüsxəsi yüklənir...", "success");
    leptos::task::spawn_local(async move {
        let Ok(headers) = Headers::new() else { return; };
        let _ = headers.set("X-Auth-Token", &tok);
        let opts = RequestInit::new();
        opts.set_method("GET");
        opts.set_mode(RequestMode::Cors);
        opts.set_headers(&headers);
        let Ok(req) = Request::new_with_str_and_init(&api_url("/api/backup"), &opts) else {
            store.show_toast("Backup sorğusu yaradılmadı", "error");
            return;
        };
        let Some(window) = web_sys::window() else { return; };
        let Ok(resp_val) = JsFuture::from(window.fetch_with_request(&req)).await else {
            store.show_toast("Serverlə əlaqə kəsildi", "error");
            return;
        };
        let Ok(resp) = resp_val.dyn_into::<Response>() else { return; };
        if resp.status() == 401 {
            force_relogin(&store, Some("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun"));
            return;
        }
        if !resp.ok() {
            store.show_toast("Baza nüsxəsini yükləmək mümkün olmadı", "error");
            return;
        }
        let Ok(blob_promise) = resp.blob() else { return; };
        let Ok(blob_val) = JsFuture::from(blob_promise).await else { return; };
        let Ok(blob) = blob_val.dyn_into::<web_sys::Blob>() else { return; };
        let Ok(obj_url) = web_sys::Url::create_object_url_with_blob(&blob) else { return; };
        if let Some(doc) = window.document() {
            if let Ok(el) = doc.create_element("a") {
                if let Ok(a) = el.dyn_into::<web_sys::HtmlAnchorElement>() {
                    a.set_href(&obj_url);
                    a.set_download("tech_control_backup.db");
                    a.click();
                }
            }
        }
        let _ = web_sys::Url::revoke_object_url(&obj_url);
    });
}
