use js_sys::{Array, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, File};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = tcHasInstallPrompt)]
    pub fn tc_has_install_prompt() -> bool;

    #[wasm_bindgen(js_name = tcTriggerPwaInstall)]
    pub fn tc_trigger_pwa_install() -> Promise;

    #[wasm_bindgen(js_name = tcGetApiBase)]
    pub fn tc_get_api_base() -> String;

    #[wasm_bindgen(js_name = tcGetAssetPrefix)]
    pub fn tc_get_asset_prefix() -> String;

    #[wasm_bindgen(js_name = tcGetApkVersion)]
    pub fn tc_get_apk_version() -> String;

    #[wasm_bindgen(js_name = tcIsCapacitor)]
    pub fn tc_is_capacitor() -> bool;

    #[wasm_bindgen(js_name = tcIsStandalone)]
    pub fn tc_is_standalone() -> bool;

    #[wasm_bindgen(js_name = tcGetTheme)]
    pub fn tc_get_theme() -> String;

    #[wasm_bindgen(js_name = tcApplyTheme)]
    pub fn tc_apply_theme(theme: &str);

    #[wasm_bindgen(js_name = tcVibrate)]
    pub fn tc_vibrate(ms: u32);

    #[wasm_bindgen(js_name = tcConfirm)]
    pub fn tc_confirm(msg: &str) -> bool;

    #[wasm_bindgen(js_name = tcOpenUrl)]
    pub fn tc_open_url(url: &str);

    #[wasm_bindgen(js_name = tcClickById)]
    pub fn tc_click_by_id(id: &str);

    #[wasm_bindgen(js_name = tcClearInputById)]
    pub fn tc_clear_input_by_id(id: &str);

    #[wasm_bindgen(js_name = tcScrollTop)]
    pub fn tc_scroll_top();

    #[wasm_bindgen(js_name = tcScrollToBottom)]
    pub fn tc_scroll_to_bottom(id: &str);

    #[wasm_bindgen(js_name = tcCreateObjectUrl)]
    pub fn tc_create_object_url(blob: &Blob) -> String;

    #[wasm_bindgen(js_name = tcRevokeObjectUrl)]
    pub fn tc_revoke_object_url(url: &str);

    #[wasm_bindgen(js_name = tcCompressImage)]
    pub fn tc_compress_image(file: &File, max_dim: u32) -> Promise;

    #[wasm_bindgen(js_name = tcStartVoiceRec)]
    pub fn tc_start_voice_rec() -> Promise;

    #[wasm_bindgen(js_name = tcStopVoiceRec)]
    pub fn tc_stop_voice_rec() -> Promise;

    #[wasm_bindgen(js_name = tcCancelVoiceRec)]
    pub fn tc_cancel_voice_rec();

    #[wasm_bindgen(js_name = tcGetVoiceExt)]
    pub fn tc_get_voice_ext() -> String;

    #[wasm_bindgen(js_name = tcFormatTimeAz)]
    pub fn tc_format_time_az(iso: &str) -> String;

    #[wasm_bindgen(js_name = tcFormatDateAz)]
    pub fn tc_format_date_az(iso: &str) -> String;

    #[wasm_bindgen(js_name = tcFormatShortDateTimeAz)]
    pub fn tc_format_short_datetime_az(iso: &str) -> String;

    #[wasm_bindgen(js_name = tcTriggerConfetti)]
    pub fn tc_trigger_confetti();
}

pub async fn compress_image_file(file: &File, max_dim: u32) -> Blob {
    let p = tc_compress_image(file, max_dim);
    match JsFuture::from(p).await {
        Ok(val) => val.dyn_into::<Blob>().unwrap_or_else(|_| file.clone().into()),
        Err(_) => file.clone().into(),
    }
}

pub async fn trigger_pwa_install() -> bool {
    let p = tc_trigger_pwa_install();
    JsFuture::from(p)
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub async fn start_voice_rec() -> String {
    let p = tc_start_voice_rec();
    JsFuture::from(p)
        .await
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| "UNAVAILABLE".to_string())
}

pub async fn stop_voice_rec() -> Option<Blob> {
    let p = tc_stop_voice_rec();
    match JsFuture::from(p).await {
        Ok(val) if !val.is_null() && !val.is_undefined() => val.dyn_into::<Blob>().ok(),
        _ => None,
    }
}

pub fn vibrate_short() {
    tc_vibrate(18);
}

pub fn vibrate_action() {
    tc_vibrate(45);
}

pub fn vibrate_error() {
    let arr = Array::new();
    arr.push(&JsValue::from_f64(80.0));
    arr.push(&JsValue::from_f64(40.0));
    arr.push(&JsValue::from_f64(80.0));
    if let Some(w) = web_sys::window() {
        let _ = w.navigator().vibrate_with_pattern(&arr);
    }
}

pub fn ls_get(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(key)
        .ok()?
}

pub fn ls_set(key: &str, val: &str) {
    if let Some(Ok(Some(st))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = st.set_item(key, val);
    }
}

pub fn ls_remove(key: &str) {
    if let Some(Ok(Some(st))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = st.remove_item(key);
    }
}

pub fn normalize_search_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.trim().chars() {
        let mapped = match ch {
            'İ' | 'I' | 'ı' => 'i',
            'Ə' | 'ə' => 'e',
            'Ş' | 'ş' => 's',
            'Ç' | 'ç' => 'c',
            'Ğ' | 'ğ' => 'g',
            'Ö' | 'ö' => 'o',
            'Ü' | 'ü' => 'u',
            _ => {
                for lc in ch.to_lowercase() {
                    out.push(lc);
                }
                continue;
            }
        };
        out.push(mapped);
    }
    out
}

pub fn score_prefix_match(name: &str, code: &str, raw_query: &str) -> u8 {
    let nq = normalize_search_text(raw_query);
    if nq.is_empty() {
        return 1;
    }
    let nn = normalize_search_text(name);
    let nc = normalize_search_text(code);
    if nn.starts_with(&nq) {
        return 4;
    }
    if nn
        .split(|c: char| c.is_whitespace() || c == '-' || c == '_' || c == '/')
        .filter(|w| !w.is_empty())
        .any(|w| w.starts_with(&nq))
    {
        return 3;
    }
    if nc.starts_with(&nq)
        || nc
            .split(|c: char| c == '-' || c == '_')
            .filter(|s| !s.is_empty())
            .any(|s| s.starts_with(&nq))
    {
        return 2;
    }
    if nq.chars().count() >= 4 && (nn.contains(&nq) || nc.contains(&nq)) {
        return 1;
    }
    0
}

pub fn get_role_badge_class(role: &str) -> String {
    let norm = normalize_search_text(role);
    let slug = norm.split_whitespace().collect::<Vec<_>>().join("-");
    let slug = if slug.is_empty() {
        "operator".to_string()
    } else {
        slug
    };
    format!("role-{}", slug)
}

pub fn format_bytes(bytes: i64) -> String {
    if bytes <= 0 {
        return String::new();
    }
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{} KB", (bytes + 512) / 1024)
    } else {
        format!("{:.1} MB", (bytes as f64) / (1024.0 * 1024.0))
    }
}

pub fn format_duration(sec: i64) -> String {
    let s = sec.max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn first_word(s: &str) -> String {
    s.split_whitespace().next().unwrap_or("").to_string()
}

pub fn now_millis() -> u64 {
    js_sys::Date::now() as u64
}

pub fn file_from_input_ev(ev: &web_sys::Event) -> Option<File> {
    let target = ev.target()?;
    let inp: web_sys::HtmlInputElement = target.dyn_into().ok()?;
    let files = inp.files()?;
    files.get(0)
}
