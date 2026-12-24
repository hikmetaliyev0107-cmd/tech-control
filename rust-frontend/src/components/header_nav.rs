use std::collections::BTreeMap;

use leptos::prelude::*;
use crate::api::{api_url, load_chat_messages};
use crate::bridge::{
    get_role_badge_class, tc_apply_theme, tc_format_time_az, tc_get_apk_version,
    tc_get_asset_prefix, tc_is_capacitor, tc_open_url, vibrate_action, vibrate_short,
};
use crate::icons::{render_category_icon, render_user_avatar};
use crate::state::{ActiveSheet, ActiveTab, AppStore};

#[component]
pub fn TopHeader(store: AppStore) -> impl IntoView {
    let user_sig = store.current_user;
    let state_sig = store.app_state;

    let my_count = Memo::new(move |_| {
        let Some(u) = user_sig.get() else {
            return 0usize;
        };
        state_sig
            .get()
            .items
            .iter()
            .filter(|i| i.current_holder_id.as_deref() == Some(u.id.as_str()))
            .count()
    });

    let has_unread = Memo::new(move |_| {
        let Some(u) = user_sig.get() else {
            return false;
        };
        if store.active_tab.get() == ActiveTab::Chat {
            return false;
        }
        let st = state_sig.get();
        let Some(meta) = st.chat_meta else {
            return false;
        };
        if meta.latest_id.is_empty() || meta.latest_sender_id == u.id {
            return false;
        }
        let seen = store.seen_map.get();
        seen.get("__global_latest").map(String::as_str) != Some(meta.latest_id.as_str())
    });

    let toggle_theme = move |_| {
        let next = if store.theme.get_untracked() == "light" {
            "dark".to_string()
        } else {
            "light".to_string()
        };
        tc_apply_theme(&next);
        store.theme.set(next);
        vibrate_short();
    };

    view! {
        <header class="app-header">
          <div class="header-user-btn" on:click=move |_| store.active_sheet.set(ActiveSheet::Profile)>
            <div class="header-avatar" id="hdr-avatar">
              {move || {
                  let av = user_sig.get().map(|u| u.avatar).unwrap_or_else(|| "👑".to_string());
                  render_user_avatar(&av, 32)
              }}
            </div>
            <div>
              <div class="header-name" id="hdr-name">
                {move || user_sig.get().map(|u| u.name).unwrap_or_else(|| "Admin / Rəhbər".to_string())}
              </div>
              <div class="header-role">
                {move || {
                    let role = user_sig.get().map(|u| u.role).unwrap_or_else(|| "OPERATOR".to_string());
                    let cls = format!("u-role-pill {}", get_role_badge_class(&role));
                    view! { <span id="hdr-role-badge" class=cls>{role}</span> }
                }}
                " · "
                <span id="hdr-holding-count" style="color:var(--text-primary);">{move || format!("{} əldə", my_count.get())}</span>
              </div>
            </div>
          </div>

          <div class="header-actions">
            <button type="button" class="theme-toggle-btn chat-hdr-btn" title="Komanda Çatı" aria-label="Komanda Çatı"
              on:click=move |_| {
                  store.switch_tab(ActiveTab::Chat);
                  leptos::task::spawn_local(async move {
                      load_chat_messages(&store, true).await;
                  });
              }>
              <svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>
              <span id="hdr-chat-badge" class=move || if has_unread.get() { "chat-unread-dot" } else { "chat-unread-dot hidden" }></span>
            </button>
            <button type="button" class="theme-toggle-btn" title="Temanı Dəyiş" aria-label="Temanı Dəyiş" on:click=toggle_theme>
              <svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/></svg>
            </button>
            <a id="hdr-install-link" href="/download" class=move || if store.is_standalone.get() { "theme-toggle-btn hidden" } else { "theme-toggle-btn" } title="Mobil App / APK" aria-label="Mobil App / APK" style="text-decoration: none;">
              <svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="6" y="2.5" width="12" height="19" rx="2.5"/><path d="M12 8v6"/><path d="m9.5 11.5 2.5 2.5 2.5-2.5"/></svg>
            </a>
          </div>
        </header>

        {move || {
            let apk_ver = tc_get_apk_version();
            let srv_ver = state_sig.get().app_version;
            if tc_is_capacitor() && !apk_ver.is_empty() && !srv_ver.is_empty() && apk_ver != srv_ver {
                let enc: String = js_sys::encode_uri_component(&srv_ver).into();
                let href = api_url(&format!("/api/apk/techcontrol.apk?v={}", enc));
                let href_click = href.clone();
                let dl_state = RwSignal::new(0u8); // 0=idle, 1=downloading, 2=done, 3=opened_browser
                let srv_ver_dl = srv_ver.clone();
                view! {
                  <div id="apk-update-banner" style="display:flex;align-items:center;justify-content:space-between;gap:10px;padding:10px 14px;margin:10px 18px 0;background:var(--orange-bg);border:1px solid var(--orange);border-radius:14px;font-size:12px;font-weight:700;">
                    <span>
                      {move || match dl_state.get() {
                          1 => format!("v{} yüklənir, gözləyin...", srv_ver_dl),
                          2 => format!("✅ v{} yükləndi! Faylı açıb Quraşdır basın", srv_ver_dl),
                          3 => format!("Brauzerdə v{} yükləməsi açıldı (bildiriş panelinə baxın)", srv_ver_dl),
                          _ => format!("Yeni tətbiq versiyası (v{}) çıxıb", srv_ver_dl),
                      }}
                    </span>
                    <button
                      type="button"
                      disabled=move || dl_state.get() == 1
                      style="padding:6px 12px;border-radius:9px;border:none;background:var(--orange);color:#fff;font-weight:800;white-space:nowrap;cursor:pointer;"
                      on:click=move |_| {
                          vibrate_action();
                          let url = href_click.clone();
                          let ver_name = format!("TechControl-v{}.apk", srv_ver);
                          dl_state.set(1);
                          store.show_toast("Yeniləmə yüklənir...", "success");
                          leptos::task::spawn_local(async move {
                              use wasm_bindgen::JsCast;
                              use wasm_bindgen_futures::JsFuture;
                              let ok = async {
                                  let w = web_sys::window()?;
                                  let resp_val = JsFuture::from(w.fetch_with_str(&url)).await.ok()?;
                                  let resp = resp_val.dyn_into::<web_sys::Response>().ok()?;
                                  if !resp.ok() { return None; }
                                  let blob_p = resp.blob().ok()?;
                                  let blob_v = JsFuture::from(blob_p).await.ok()?;
                                  let blob = blob_v.dyn_into::<web_sys::Blob>().ok()?;
                                  let obj_url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
                                  let doc = w.document()?;
                                  let el = doc.create_element("a").ok()?;
                                  let a = el.dyn_into::<web_sys::HtmlAnchorElement>().ok()?;
                                  a.set_href(&obj_url);
                                  a.set_download(&ver_name);
                                  a.click();
                                  let _ = web_sys::Url::revoke_object_url(&obj_url);
                                  Some(())
                              }.await;
                              if ok.is_some() {
                                  dl_state.set(2);
                                  store.show_toast("✅ Yeniləmə yükləndi! Faylı açıb Quraşdır basın", "success");
                              } else {
                                  dl_state.set(3);
                                  store.show_toast("Brauzerdə yükləmə açıldı — bildiriş panelindən yoxlayın", "warn");
                                  tc_open_url(&url);
                              }
                          });
                      }
                    >
                      {move || match dl_state.get() {
                          1 => "⏳ Yüklənir...",
                          2 => "Təkrar Yüklə",
                          3 => "Yenidən Aç",
                          _ => "Yenilə",
                      }}
                    </button>
                  </div>
                }.into_any()
            } else {
                ().into_any()
            }
        }}
    }
}

#[component]
pub fn MyGearShelf(store: AppStore) -> impl IntoView {
    let my_items = Memo::new(move |_| {
        let Some(u) = store.current_user.get() else {
            return Vec::new();
        };
        store
            .app_state
            .get()
            .items
            .into_iter()
            .filter(|i| i.current_holder_id.as_deref() == Some(u.id.as_str()))
            .collect::<Vec<_>>()
    });

    let kit_groups = Memo::new(move |_| {
        let mut map: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for it in my_items.get() {
            if let Some(kid) = &it.active_kit_id {
                let entry = map.entry(kid.clone()).or_insert_with(|| {
                    (
                        it.active_kit_name
                            .clone()
                            .unwrap_or_else(|| "Dəst".to_string()),
                        0,
                    )
                });
                entry.1 += 1;
            }
        }
        map.into_iter()
            .map(|(id, (name, cnt))| (id, name, cnt))
            .collect::<Vec<_>>()
    });

    view! {
        <section id="my-gear-shelf" class=move || if my_items.get().is_empty() { "my-gear-container hidden" } else { "my-gear-container" }>
          <div class="section-header">
            <div class="section-title">
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="color:var(--orange);flex-shrink:0;"><path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/><circle cx="12" cy="13" r="3"/></svg>
              <span>"MƏNDƏ OLANLAR"</span>
              <span id="my-gear-badge" class="section-counter">{move || my_items.get().len()}</span>
            </div>
            {move || {
                let len = my_items.get().len();
                if len >= 2 {
                    view! {
                      <button id="btn-bulk-return-shelf" type="button" class="mg-return-btn" style="padding:6px 12px; font-size:11px;" on:click=move |_| store.active_sheet.set(ActiveSheet::BulkReturn)>
                        {format!("↩️ Hamısını Qaytar ({})", len)}
                      </button>
                    }.into_any()
                } else {
                    ().into_any()
                }
            }}
          </div>

          {move || {
              let kgs = kit_groups.get();
              if kgs.is_empty() {
                  ().into_any()
              } else {
                  view! {
                    <div id="my-kits-return-strip" style="display:flex; flex-wrap:wrap; gap:6px; margin-bottom:8px;">
                      {kgs.into_iter().map(|(kid, kname, cnt)| {
                          let kid_btn = kid.clone();
                          view! {
                            <button type="button" class="kit-return-pill" on:click=move |_| store.active_sheet.set(ActiveSheet::KitReturn(kid_btn.clone()))>
                              {format!("🎒 Dəsti Qaytar: {} ({} ədəd)", kname, cnt)}
                            </button>
                          }
                      }).collect_view()}
                    </div>
                  }.into_any()
              }
          }}

          <div class="my-gear-scroll" id="my-gear-list">
            {move || my_items.get().into_iter().map(|item| {
                let code_btn = item.code.clone();
                let time_str = item.last_action_date.as_deref().map(tc_format_time_az).unwrap_or_else(|| "Yeni".to_string());
                view! {
                  <div class="my-gear-card">
                    <div class="mg-top">
                      <div class="mg-icon">{render_category_icon(&item.category)}</div>
                      <button type="button" class="mg-return-btn" on:click=move |_| store.active_sheet.set(ActiveSheet::ReturnItem(code_btn.clone()))>
                        "↩ Qaytar"
                      </button>
                    </div>
                    <div class="mg-name" title=item.name.clone()>{format!("{} #{:02}", item.name, item.unit_number)}</div>
                    <div><span class="mg-code">{item.code.clone()}</span></div>
                    <div class="mg-date">{format!("Saat: {}", time_str)}</div>
                  </div>
                }
            }).collect_view()}
          </div>
        </section>
    }
}

#[component]
pub fn StatsAndQuickActions(store: AppStore) -> impl IntoView {
    let stats = Memo::new(move |_| store.app_state.get().stats);

    let quick_return = move |_| {
        let Some(u) = store.current_user.get_untracked() else {
            return;
        };
        let mine: Vec<String> = store
            .app_state
            .get_untracked()
            .items
            .into_iter()
            .filter(|i| i.current_holder_id.as_deref() == Some(u.id.as_str()))
            .map(|i| i.code)
            .collect();
        if mine.is_empty() {
            store.show_toast("Hazırda üzərinizdə qaytarılacaq avadanlıq yoxdur", "warn");
        } else if mine.len() == 1 {
            store.active_sheet.set(ActiveSheet::ReturnItem(mine[0].clone()));
        } else {
            store.active_sheet.set(ActiveSheet::BulkReturn);
        }
    };

    view! {
        <div class="stats-strip">
          <div class="stat-pill green" on:click=move |_| store.switch_tab(ActiveTab::Catalog)>
            <div class="stat-pill-val" id="stat-avail">{move || stats.get().available}</div>
            <div class="stat-pill-lbl">"Anbarda Hazır"</div>
          </div>
          <div class="stat-pill orange" on:click=move |_| store.switch_tab(ActiveTab::People)>
            <div class="stat-pill-val" id="stat-inuse">{move || stats.get().in_use}</div>
            <div class="stat-pill-lbl">"Çəkilişdə / Əldə"</div>
          </div>
          <div class="stat-pill red" on:click=move |_| store.switch_tab(ActiveTab::Damages)>
            <div class="stat-pill-val" id="stat-dmg">{move || stats.get().damaged}</div>
            <div class="stat-pill-lbl">"Zədə / Nasaz"</div>
          </div>
        </div>

        <section class="quick-actions-wrap">
          <div class="quick-actions-grid">
            <button type="button" class="qa-card qa-green" on:click=quick_return>
              <span class="qa-icon" aria-hidden="true"><svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5v0a5.5 5.5 0 0 1-5.5 5.5H11"/></svg></span>
              <span class="qa-text"><span class="qa-title">"Qaytar"</span><span class="qa-sub">"Bazaya təhvil"</span></span>
            </button>
            <button type="button" class="qa-card qa-red" on:click=move |_| store.active_sheet.set(ActiveSheet::ReportDamage)>
              <span class="qa-icon" aria-hidden="true"><svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg></span>
              <span class="qa-text"><span class="qa-title">"Qüsur bildir"</span><span class="qa-sub">"Akt + Foto"</span></span>
            </button>
            <button type="button" class="qa-card qa-blue" on:click=move |_| store.switch_tab(ActiveTab::Kits)>
              <span class="qa-icon" aria-hidden="true"><svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="7" width="18" height="13" rx="2"/><path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M3 13h18"/></svg></span>
              <span class="qa-text"><span class="qa-title">"Dəstlər"</span><span class="qa-sub">"Hazır paket"</span></span>
            </button>
          </div>
        </section>
    }
}

#[component]
pub fn BottomSidebarNav(store: AppStore) -> impl IntoView {
    let icon_src = format!("{}icon-192.png", tc_get_asset_prefix());
    let is_admin = Memo::new(move |_| {
        store
            .current_user
            .get()
            .map(|u| u.role == "ADMIN")
            .unwrap_or(false)
    });

    let has_unread = Memo::new(move |_| {
        let Some(u) = store.current_user.get() else {
            return false;
        };
        if store.active_tab.get() == ActiveTab::Chat {
            return false;
        }
        let st = store.app_state.get();
        let Some(meta) = st.chat_meta else {
            return false;
        };
        if meta.latest_id.is_empty() || meta.latest_sender_id == u.id {
            return false;
        }
        store.seen_map.get().get("__global_latest").map(String::as_str) != Some(meta.latest_id.as_str())
    });

    let cls_for = move |tab: ActiveTab, extra: &str| {
        let active = if store.active_tab.get() == tab { " active" } else { "" };
        format!("nav-tab-btn {}{}", extra, active)
    };

    let more_cls = move || {
        let is_more = matches!(
            store.active_tab.get(),
            ActiveTab::Studios | ActiveTab::Damages | ActiveTab::Admin | ActiveTab::History
        );
        if is_more {
            "nav-tab-btn mobile-only-nav active"
        } else {
            "nav-tab-btn mobile-only-nav"
        }
    };

    view! {
        <nav class="bottom-nav">
          <div class="sidebar-brand">
            <div class="sb-logo"><img src=icon_src alt="Tech Control" style="width:100%;height:100%;object-fit:cover;transform:scale(1.18);display:block;"/></div>
            <div>
              <div class="sb-title">"TECH CONTROL"</div>
              <div class="sb-status"><span class="live-dot"></span> " Canlı Anbar"</div>
            </div>
          </div>

          <div class=move || cls_for(ActiveTab::Catalog, "") on:click=move |_| store.switch_tab(ActiveTab::Catalog)>
            <div class="nav-tab-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/></svg></div>
            <div class="nav-tab-label">"Anbar"</div>
          </div>

          <div class=move || cls_for(ActiveTab::People, "") on:click=move |_| store.switch_tab(ActiveTab::People)>
            <div class="nav-tab-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg></div>
            <div class="nav-tab-label">"Kimdə Nə"</div>
          </div>

          <div class=move || cls_for(ActiveTab::Kits, "") on:click=move |_| store.switch_tab(ActiveTab::Kits)>
            <div class="nav-tab-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="7" width="18" height="13" rx="2"/><path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M3 13h18"/></svg></div>
            <div class="nav-tab-label">"Dəstlər"</div>
          </div>

          <div class=move || cls_for(ActiveTab::Studios, "desktop-only-nav") on:click=move |_| store.switch_tab(ActiveTab::Studios)>
            <div class="nav-tab-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="2" width="16" height="20" rx="2"/><path d="M9 22v-4h6v4"/><path d="M8 6h.01"/><path d="M16 6h.01"/><path d="M12 6h.01"/><path d="M12 10h.01"/><path d="M12 14h.01"/><path d="M16 10h.01"/><path d="M16 14h.01"/><path d="M8 10h.01"/><path d="M8 14h.01"/></svg></div>
            <div class="nav-tab-label">"Studiya"</div>
          </div>

          <div class=move || cls_for(ActiveTab::Damages, "desktop-only-nav") on:click=move |_| store.switch_tab(ActiveTab::Damages)>
            <div class="nav-tab-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg></div>
            <div class="nav-tab-label">"Zədə"</div>
          </div>

          <div class=move || cls_for(ActiveTab::Chat, "") id="nav-btn-chat" style="position:relative;" on:click=move |_| {
              store.switch_tab(ActiveTab::Chat);
              leptos::task::spawn_local(async move {
                  load_chat_messages(&store, true).await;
              });
          }>
            <div class="nav-tab-icon">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>
              <span id="nav-chat-badge" class=move || if has_unread.get() { "nav-badge" } else { "nav-badge hidden" }>"1"</span>
            </div>
            <div class="nav-tab-label">"Çat"</div>
          </div>

          <div
            class=move || {
                let base = cls_for(ActiveTab::Admin, "desktop-only-nav");
                if is_admin.get() { base } else { format!("{} hidden", base) }
            }
            id="nav-btn-admin"
            on:click=move |_| store.switch_tab(ActiveTab::Admin)
          >
            <div class="nav-tab-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/></svg></div>
            <div class="nav-tab-label">"İdarə"</div>
          </div>

          <div class=more_cls id="nav-btn-more" on:click=move |_| store.active_sheet.set(ActiveSheet::MobileMore)>
            <div class="nav-tab-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="6" x2="20" y2="6"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="18" x2="20" y2="18"/></svg></div>
            <div class="nav-tab-label">"Digər"</div>
          </div>
        </nav>
    }
}

#[component]
pub fn FloatingBulkBar(store: AppStore) -> impl IntoView {
    let selected_cnt = Memo::new(move |_| store.selected_bulk_codes.get().len());

    let execute_bulk = move |_| {
        let codes: Vec<String> = store
            .selected_bulk_codes
            .get_untracked()
            .into_iter()
            .collect();
        if codes.is_empty() {
            return;
        }
        vibrate_short();
        store.active_sheet.set(ActiveSheet::ConfirmBulkCheckout(codes));
    };

    let bar_cls = move || {
        if selected_cnt.get() > 0 { "bulk-action-bar" } else { "bulk-action-bar hidden" }
    };

    view! {
        <div id="bulk-action-bar" class=bar_cls>
          <div>
            <div style="font-size: 13px; font-weight: 900; color: white;">
              <span id="bulk-selected-count">{move || selected_cnt.get()}</span>" avadanlıq seçildi"
            </div>
            <div style="font-size: 10px; color: rgba(255,255,255,0.85);">"Hamısı bir dəfəlik adınıza keçiriləcək"</div>
          </div>
          <div style="display:flex; gap:6px; align-items:center;">
            <button type="button" class="bulk-confirm-btn" on:click=execute_bulk>"✋ Hamısını Götür"</button>
            <button type="button" class="bulk-cancel-btn" on:click=move |_| {
                store.selected_bulk_codes.update(|s| s.clear());
                store.bulk_select_mode.set(false);
            }>"✕"</button>
          </div>
        </div>
    }
}
