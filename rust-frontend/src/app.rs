use std::collections::HashMap;

use leptos::prelude::*;
use tech_control_shared::{MeResponse, UserDto};
use wasm_bindgen::{closure::Closure, JsCast};

use crate::api::{api_get, fetch_app_state, fetch_login_users, force_relogin, load_chat_messages};
use crate::bridge::{ls_get, ls_remove, ls_set, tc_apply_theme, tc_has_install_prompt, tc_is_standalone};
use crate::components::admin::{AdminTab, HistoryTab};
use crate::components::catalog::CatalogTab;
use crate::components::chat::ChatTab;
use crate::components::damages::DamagesTab;
use crate::components::header_nav::{
    BottomSidebarNav, FloatingBulkBar, MyGearShelf, StatsAndQuickActions, TopHeader,
};
use crate::components::kits::KitsTab;
use crate::components::people::PeopleTab;
use crate::components::sheets::SheetsHost;
use crate::components::splash::SplashScreen;
use crate::components::studios::StudiosTab;
use crate::state::{sleep_ms, ActiveSheet, ActiveTab, AppStore};

#[component]
pub fn App() -> impl IntoView {
    let saved_token = ls_get("tc_token").filter(|s| !s.is_empty());
    let saved_user: Option<UserDto> = ls_get("tc_user")
        .and_then(|s| serde_json::from_str::<UserDto>(&s).ok())
        .filter(|u| !u.id.is_empty());
    let (init_user, init_token) = if saved_token.is_some() && saved_user.is_some() {
        (saved_user, saved_token)
    } else {
        ls_remove("tc_token");
        ls_remove("tc_user");
        (None, None)
    };

    let cached_users: Vec<UserDto> = ls_get("tc_cached_users")
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let seen_map: HashMap<String, String> = ls_get("tc_chat_seen_map")
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let store = AppStore::new(
        cached_users,
        init_user.clone(),
        init_token.clone(),
        seen_map,
        tc_is_standalone(),
    );

    tc_apply_theme(&store.theme.get_untracked());
    store.install_available.set(tc_has_install_prompt());

    // Listen to beforeinstallprompt event
    if let Some(w) = web_sys::window() {
        let cb = Closure::<dyn Fn()>::new(move || {
            store.install_available.set(true);
        });
        let _ = w.add_event_listener_with_callback("tc-install-available", cb.as_ref().unchecked_ref());
        cb.forget();

        // Listen to browser back / popstate to close open sheet or return to catalog
        let pb = Closure::<dyn Fn()>::new(move || {
            if store.active_sheet.get_untracked() != ActiveSheet::None {
                store.close_sheets();
            } else if store.active_tab.get_untracked() != ActiveTab::Catalog {
                store.switch_tab(ActiveTab::Catalog);
            }
        });
        let _ = w.add_event_listener_with_callback("popstate", pb.as_ref().unchecked_ref());
        pb.forget();

        // Dismiss transient popups/attach menus/toasts when scrolling the screen
        let sc = Closure::<dyn Fn()>::new(move || {
            if store.chat_attach_open.get_untracked() {
                store.chat_attach_open.set(false);
            }
            if store.toast.get_untracked().visible {
                store.toast.update(|t| t.visible = false);
            }
        });
        let _ = w.add_event_listener_with_callback("scroll", sc.as_ref().unchecked_ref());
        sc.forget();
    }

    // URL tab deep-link (?tab=chat|kits|...)
    if let Some(w) = web_sys::window() {
        if let Ok(search) = w.location().search() {
            for pair in search.trim_start_matches('?').split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if k == "tab" {
                        match v {
                            "people" => store.active_tab.set(ActiveTab::People),
                            "kits" => store.active_tab.set(ActiveTab::Kits),
                            "studios" => store.active_tab.set(ActiveTab::Studios),
                            "damages" => store.active_tab.set(ActiveTab::Damages),
                            "chat" => store.active_tab.set(ActiveTab::Chat),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    // Initial state & session verification + background polling
    leptos::task::spawn_local(async move {
        if store.current_user.get_untracked().is_some() && store.auth_token.get_untracked().is_some() {
            match api_get::<MeResponse>(&store, "/api/auth/me").await {
                Ok(me) => {
                    if let Ok(js) = serde_json::to_string(&me.user) {
                        ls_set("tc_user", &js);
                    }
                    store.current_user.set(Some(me.user));
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) if e == "Sessiya bitdi" => {
                    force_relogin(&store, Some("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun"));
                    let _ = fetch_login_users(&store).await;
                }
                Err(_) => {
                    let _ = fetch_app_state(&store).await;
                }
            }
        } else {
            let _ = fetch_login_users(&store).await;
            // If server was waking up from cold start, retry fast until users arrive
            for _ in 0..8 {
                if !store.cached_users.get_untracked().is_empty() {
                    break;
                }
                sleep_ms(2500).await;
                let _ = fetch_login_users(&store).await;
            }
        }
    });

    // Live polling loop: 7s for general state, 3s for active chat (paused when tab is hidden)
    leptos::task::spawn_local(async move {
        let mut tick: u32 = 0;
        loop {
            sleep_ms(3000).await;
            tick = tick.wrapping_add(1);
            let is_hidden = web_sys::window()
                .and_then(|w| w.document())
                .map(|d| d.visibility_state() == web_sys::VisibilityState::Hidden)
                .unwrap_or(false);
            if is_hidden {
                continue;
            }
            if store.current_user.get_untracked().is_some() {
                if store.active_tab.get_untracked() == ActiveTab::Chat {
                    load_chat_messages(&store, false).await;
                }
                if tick % 2 == 0 {
                    let _ = fetch_app_state(&store).await;
                }
            } else if tick % 2 == 0 && store.cached_users.get_untracked().is_empty() {
                let _ = fetch_login_users(&store).await;
            }
        }
    });

    let is_logged_in = Memo::new(move |_| store.current_user.get().is_some());

    view! {
        <>
          <div id="toast" class=move || {
              let t = store.toast.get();
              if t.visible { format!("toast show {}", t.kind) } else { "toast".to_string() }
          }>
            <span id="toast-icon">{move || match store.toast.get().kind.as_str() { "success" => "✅", "error" => "❌", _ => "⚡" }}</span>
            <span id="toast-text">{move || store.toast.get().msg}</span>
          </div>

          {move || if !is_logged_in.get() {
              view! { <SplashScreen store=store/> }.into_any()
          } else {
              view! {
                <div id="main-app">
                  <TopHeader store=store/>
                  <MyGearShelf store=store/>
                  <StatsAndQuickActions store=store/>
                  <main class="tab-content">
                    {move || match store.active_tab.get() {
                        ActiveTab::Catalog => view! { <CatalogTab store=store/> }.into_any(),
                        ActiveTab::People => view! { <PeopleTab store=store/> }.into_any(),
                        ActiveTab::Kits => view! { <KitsTab store=store/> }.into_any(),
                        ActiveTab::Studios => view! { <StudiosTab store=store/> }.into_any(),
                        ActiveTab::Damages => view! { <DamagesTab store=store/> }.into_any(),
                        ActiveTab::Chat => view! { <ChatTab store=store/> }.into_any(),
                        ActiveTab::History => view! { <HistoryTab store=store/> }.into_any(),
                        ActiveTab::Admin => view! { <AdminTab store=store/> }.into_any(),
                    }}
                  </main>
                  <BottomSidebarNav store=store/>
                  <FloatingBulkBar store=store/>
                  <SheetsHost store=store/>
                </div>
              }.into_any()
          }}
        </>
    }
}
