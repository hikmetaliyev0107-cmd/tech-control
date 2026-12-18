use leptos::prelude::*;
use tech_control_shared::{ApiOk, HistoryDto};
use web_sys::FormData;

use crate::api::{api_post_empty, api_post_form, fetch_app_state, open_backup_download};
use crate::bridge::{
    file_from_input_ev, normalize_search_text, tc_clear_input_by_id, tc_click_by_id, tc_confirm,
    tc_format_date_az, tc_format_time_az,
};
use crate::state::{ActiveSheet, ActiveTab, AppStore};

pub fn render_history_action_label(h: &HistoryDto) -> AnyView {
    let uname = h.user_name.clone().unwrap_or_else(|| "Əməkdaş".to_string());
    let note = h.note.clone().unwrap_or_default();
    match h.action.as_str() {
        "checkout" => view! {
            <span>
              "📤 "<strong>{uname}</strong>" anbardan götürdü"
              {if !note.is_empty() { view! { <span style="color:var(--text-muted);">{format!(" · {}", note)}</span> }.into_any() } else { ().into_any() }}
            </span>
        }.into_any(),
        "handover" => {
            let from_u = h.from_user_name.clone().unwrap_or_else(|| "S1 Anbar".to_string());
            let to_u = h.to_user_name.clone().unwrap_or_else(|| "Əməkdaş".to_string());
            view! { <span>"🤝 "<strong>{from_u}</strong>" ➔ "<strong>{to_u}</strong>" təhvil aldı"</span> }.into_any()
        }
        "return" => {
            let st_n = h.studio_name.clone().unwrap_or_else(|| "S1 — Fatimiyyə".to_string());
            view! { <span>"↩️ "<strong>{uname}</strong>{format!(" ➔ {} qaytardı", st_n)}</span> }.into_any()
        }
        "kit_checkout" => view! { <span>"🎒 "<strong>{uname}</strong>{format!(" dəstlə götürdü ({})", note)}</span> }.into_any(),
        "kit_return" => {
            let st_n = h.studio_name.clone().unwrap_or_else(|| "S1".to_string());
            view! { <span>"🎒 "<strong>{uname}</strong>{format!(" dəsti qaytardı ({})", st_n)}</span> }.into_any()
        }
        "damage_resolved" => view! { <span>"✅ "<strong>{h.user_name.clone().unwrap_or_else(|| "Texnik".to_string())}</strong>" zədəni həll etdi"</span> }.into_any(),
        "delete_item" => view! { <span>"🗑️ "<strong>{h.user_name.clone().unwrap_or_else(|| "Admin".to_string())}</strong>" bazadan sildi"</span> }.into_any(),
        "status_change" => view! { <span>"⚙️ "<strong>{h.user_name.clone().unwrap_or_else(|| "Admin".to_string())}</strong>{format!(" statusu dəyişdi: {}", note)}</span> }.into_any(),
        _ => view! { <span>"⚠️ "<strong>{uname}</strong>{format!(" qüsur qeyd etdi: {}", note)}</span> }.into_any(),
    }
}

#[component]
pub fn HistoryTab(store: AppStore) -> impl IntoView {
    let search = RwSignal::new(String::new());

    let clear_dmg_logs = move |_| {
        if !tc_confirm("Bütün zədə və təmir tarixçə qeydlərini silmək istəyirsiniz?") {
            return;
        }
        leptos::task::spawn_local(async move {
            match api_post_empty::<ApiOk>(&store, "/api/history/clear-damage-logs").await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    let del_entry = move |hid: String| {
        if !tc_confirm("Bu tarixçə qeydini silmək istəyirsiniz?") {
            return;
        }
        leptos::task::spawn_local(async move {
            let enc: String = js_sys::encode_uri_component(&hid).into();
            let url = format!("/api/history/delete/{}", enc);
            match api_post_empty::<ApiOk>(&store, &url).await {
                Ok(_) => {
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <section id="tab-history" class="tab-pane active">
          <div style="display:flex; justify-content:space-between; align-items:center; gap:8px; flex-wrap:wrap; margin-bottom:10px;">
            <div style="font-size: 15px; font-weight: 900;">"📜 Avadanlıq Tarixçəsi (Yalnız Admin)"</div>
            <div style="display:flex; gap:6px;">
              <button type="button" class="btn-upload-avatar" style="color:var(--red);" on:click=clear_dmg_logs>"🧹 Təmir Qeydlərini Sil"</button>
              <button type="button" class="btn-upload-avatar" on:click=move |_| store.switch_tab(ActiveTab::Admin)>"← Admin Paneli"</button>
            </div>
          </div>

          <div class="search-wrapper">
            <span class="search-icon-pos">"🔍"</span>
            <input
              type="text"
              id="history-search-input"
              class="search-input"
              placeholder="Avadanlıq kodu, adı və ya əməkdaş adı axtar..."
              prop:value=move || search.get()
              on:input=move |ev| search.set(event_target_value(&ev))
            />
          </div>

          <div id="history-container">
            {move || {
                let is_admin = store.current_user.get().map(|u| u.role == "ADMIN").unwrap_or(false);
                if !is_admin {
                    return view! { <div style="text-align:center; padding:30px; color:var(--red); font-weight:700; font-size:13px;">"🔒 Bu bölmə yalnız Admin üçündür"</div> }.into_any();
                }

                let q = normalize_search_text(&search.get());
                let rows: Vec<HistoryDto> = store.app_state.get().history.into_iter().filter(|h| {
                    if q.is_empty() { return true; }
                    let fields = [
                        h.item_code.as_deref().unwrap_or(""),
                        h.item_name.as_deref().unwrap_or(""),
                        h.user_name.as_deref().unwrap_or(""),
                        h.from_user_name.as_deref().unwrap_or(""),
                        h.to_user_name.as_deref().unwrap_or(""),
                    ];
                    fields.iter().any(|f| normalize_search_text(f).contains(&q))
                }).take(150).collect();

                if rows.is_empty() {
                    return view! { <div style="text-align:center; padding:30px; color:var(--text-muted); font-size:13px;">"Uyğun tarixçə qeydi tapılmadı"</div> }.into_any();
                }

                rows.into_iter().map(|h| {
                    let date = tc_format_date_az(&h.timestamp);
                    let time = tc_format_time_az(&h.timestamp);
                    let hid = h.id.clone();
                    let unit_str = h.unit_number.map(|n| format!(" #{:02}", n)).unwrap_or_default();
                    let title = format!("{}{}", h.item_name.clone().unwrap_or_default(), unit_str);
                    let code = h.item_code.clone().unwrap_or_default();
                    view! {
                      <div style="background:var(--bg-surface); border:1px solid var(--border-color); border-left:3px solid var(--orange); border-radius:0 12px 12px 0; padding:10px 14px; margin-bottom:8px; font-size:12px;">
                        <div style="display:flex; justify-content:space-between; align-items:center; gap:8px; margin-bottom:4px;">
                          <div>
                            <span class="gr-code-pill">{code}</span>
                            <strong style="margin-left:4px;">{title}</strong>
                          </div>
                          <div style="display:flex; align-items:center; gap:6px;">
                            <span style="font-size:10px; color:var(--text-muted); font-weight:600;">{format!("{} · {}", date, time)}</span>
                            <button type="button" class="chat-del-btn" on:click=move |_| del_entry(hid.clone()) title="Tarixçədən sil">"🗑️"</button>
                          </div>
                        </div>
                        <div>{render_history_action_label(&h)}</div>
                      </div>
                    }
                }).collect_view().into_any()
            }}
          </div>
        </section>
    }
}

#[component]
pub fn AdminTab(store: AppStore) -> impl IntoView {
    let on_restore_db = move |ev: web_sys::Event| {
        let Some(file) = file_from_input_ev(&ev) else {
            return;
        };
        if !tc_confirm("Mövcud bazanı seçdiyiniz backup (.db) faylı ilə əvəz etmək istədiyinizə əminsiniz?") {
            tc_clear_input_by_id("admin-restore-db-input");
            return;
        }
        leptos::task::spawn_local(async move {
            let Ok(fd) = FormData::new() else {
                tc_clear_input_by_id("admin-restore-db-input");
                return;
            };
            let _ = fd.append_with_blob("file", &file);
            match api_post_form::<ApiOk>(&store, "/api/backup/restore", &fd).await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
            tc_clear_input_by_id("admin-restore-db-input");
        });
    };

    view! {
        <section id="tab-admin" class="tab-pane active">
          <div style="font-size: 16px; font-weight: 900; margin-bottom: 14px; color: var(--orange);">
            "⚙️ Admin İdarəetmə Paneli"
          </div>

          <div style="display: flex; flex-direction: column; gap: 10px;">
            <button type="button" class="sheet-btn orange" on:click=move |_| {
                if store.current_user.get_untracked().map(|u| u.role == "ADMIN").unwrap_or(false) {
                    store.switch_tab(ActiveTab::History);
                } else {
                    store.show_toast("Avadanlıq tarixçəsini yalnız Admin görə bilər!", "error");
                }
            }>
              "📜 Avadanlıq Tarixçəsi (Kim Nə Vaxt Götürüb / Qaytarıb)"
            </button>

            <button type="button" class="sheet-btn orange" on:click=move |_| store.active_sheet.set(ActiveSheet::AddGear)>
              "➕ Yeni Avadanlıq Əlavə Et"
            </button>

            <button type="button" class="sheet-btn outline" style="border-color: rgba(239, 68, 68, 0.4); color: #f87171;" on:click=move |_| store.active_sheet.set(ActiveSheet::ManageGear)>
              "🗑️ Avadanlıqları Sil və İdarə Et"
            </button>

            <button type="button" class="sheet-btn outline" on:click=move |_| {
                store.kit_builder_selected.set(Vec::new());
                store.active_sheet.set(ActiveSheet::CreateKit);
            }>
              "🎒 Yeni Çəkiliş Dəsti Yarat"
            </button>

            <button type="button" class="sheet-btn outline" on:click=move |_| store.active_sheet.set(ActiveSheet::EditUsers)>
              "👥 İşçilərin Adlarını və Rollarını Dəyiş"
            </button>

            <button type="button" class="sheet-btn outline" on:click=move |_| open_backup_download(&store)>
              "💾 Bütün Bazanın Nüsxəsini Yüklə (Backup .db)"
            </button>

            <input type="file" id="admin-restore-db-input" accept=".db,.sqlite,.sqlite3" class="hidden" on:change=on_restore_db/>
            <button type="button" class="sheet-btn outline" on:click=move |_| tc_click_by_id("admin-restore-db-input")>
              "♻️ Baza Nüsxəsini Bərpa Et (Import .db)"
            </button>

            <a href="/static/TechControl_FullProject.zip" download="TechControl_FullProject.zip" class="sheet-btn outline" style="text-align: center; text-decoration: none; color: var(--text-primary);">
              "📦 Bütün Layihə Kodlarını Yüklə (.ZIP)"
            </a>
          </div>
        </section>
    }
}
