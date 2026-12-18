use leptos::prelude::*;

use crate::api::media_url;
use crate::bridge::tc_get_asset_prefix;

pub const CATEGORIES: [&str; 11] = [
    "Kameralar",
    "Obyektivlər",
    "İşıqlar",
    "Ştativ və dayaqlar",
    "Batareya və adapterlər",
    "Stabilizatorlar",
    "Simsiz ötürücülər",
    "Softbox və modifikatorlar",
    "İşıq aksesuarları",
    "Çantalar",
    "Digər avadanlıqlar",
];

pub const AVATAR_PRESETS: [&str; 24] = [
    "👑", "🎬", "📹", "💡", "🛠️", "🎙️", "🎧", "📸", "⚡", "🎯", "🕶️", "🚀",
    "⭐", "🔥", "🦁", "🦅", "🐺", "🦾", "👔", "🎩", "🎨", "💼", "💻", "🔮",
];

pub const ROLE_OPTIONS_ALL: [(&str, &str); 6] = [
    ("OPERATOR", "📹 OPERATOR"),
    ("İŞIQ RƏSSAMI", "💡 İŞIQ RƏSSAMI"),
    ("TEXNİK", "🛠️ TEXNİK"),
    ("REJİSSOR", "🎬 REJİSSOR"),
    ("ADMIN", "👑 ADMIN"),
    ("VIEWER", "👁️ VIEWER"),
];

pub fn role_options(include_admin: bool) -> Vec<(&'static str, &'static str)> {
    ROLE_OPTIONS_ALL
        .iter()
        .copied()
        .filter(|(val, _)| include_admin || *val != "ADMIN")
        .collect()
}

pub fn render_category_icon(category: &str) -> AnyView {
    let prefix = tc_get_asset_prefix();
    match category {
        "Kameralar" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5"/>
                <rect x="2" y="6" width="14" height="12" rx="2.2"/>
            </svg>
        }.into_any(),
        "Obyektivlər" => {
            let src = format!("{}icons/lens.png?v=5", prefix);
            view! { <img src=src class="cat-svg-icon" alt="Obyektiv"/> }.into_any()
        }
        "İşıqlar" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5"/>
                <path d="M9 18h6"/>
                <path d="M10 22h4"/>
            </svg>
        }.into_any(),
        "Ştativ və dayaqlar" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="8.5" y="3" width="7" height="3.5" rx="1" fill="currentColor" fill-opacity="0.14"/>
                <path d="M8.5 4.75H4.5L3 3.5"/>
                <path d="M12 6.5V20"/>
                <path d="M10 6.5 6 21"/>
                <path d="M14 6.5 18 21"/>
                <path d="M8.3 13.5h7.4"/>
            </svg>
        }.into_any(),
        "Batareya və adapterlər" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="2" y="7" width="16" height="10" rx="2"/>
                <line x1="22" y1="11" x2="22" y2="13"/>
                <line x1="6" y1="10" x2="6" y2="14"/>
                <line x1="10" y1="10" x2="10" y2="14"/>
            </svg>
        }.into_any(),
        "Stabilizatorlar" => {
            let src = format!("{}icons/stabilizer.png?v=5", prefix);
            view! { <img src=src class="cat-svg-icon" alt="Stabilizator"/> }.into_any()
        }
        "Simsiz ötürücülər" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9"/>
                <path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5"/>
                <circle cx="12" cy="12" r="2"/>
                <path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5"/>
                <path d="M19.1 4.9C23 8.8 23 15.1 19.1 19"/>
            </svg>
        }.into_any(),
        "Softbox və modifikatorlar" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M7.5 3.5h9l4.5 4.5v8l-4.5 4.5h-9L3 16V8l4.5-4.5z" fill="currentColor" fill-opacity="0.12"/>
                <circle cx="12" cy="12" r="3.2"/>
                <path d="M12 3.5v5.3M12 15.2v5.3M3 12h5.8M15.2 12H21"/>
            </svg>
        }.into_any(),
        "İşıq aksesuarları" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="12" cy="12" r="8" fill="currentColor" fill-opacity="0.12"/>
                <circle cx="12" cy="12" r="4.5"/>
                <circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none"/>
                <path d="M12 2v2M12 20v2M2 12h2M20 12h2"/>
            </svg>
        }.into_any(),
        "Çantalar" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="3" y="7" width="18" height="13" rx="2"/>
                <path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
                <path d="M3 13h18"/>
            </svg>
        }.into_any(),
        "Digər avadanlıqlar" => view! {
            <svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3Z" fill="currentColor" fill-opacity="0.12"/>
                <path d="m6.2 5.3 3.1 3.9"/>
                <path d="m12.4 3.4 3.1 4"/>
                <path d="M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>
            </svg>
        }.into_any(),
        _ => view! { <span>"📦"</span> }.into_any(),
    }
}

pub fn render_user_avatar(avatar: &str, size: u32) -> AnyView {
    let av = if avatar.trim().is_empty() { "👤" } else { avatar };
    if av.starts_with('/') || av.starts_with("http") || av.starts_with("data:") {
        let src = media_url(av);
        let style = format!(
            "width:{}px; height:{}px; border-radius:50%; object-fit:cover; display:inline-block; vertical-align:middle;",
            size, size
        );
        view! { <img src=src class="u-avatar-img" alt="avatar" style=style/> }.into_any()
    } else {
        view! { <span>{av.to_string()}</span> }.into_any()
    }
}
