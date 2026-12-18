use leptos::prelude::*;
use tech_control_shared::{ApiOk, BulkHandoverReq};

use crate::api::{api_post_json, fetch_app_state, load_chat_messages};
use crate::bridge::{get_role_badge_class, tc_confirm, tc_trigger_confetti, vibrate_action};
use crate::icons::{render_category_icon, render_user_avatar};
use crate::state::{ActiveSheet, ActiveTab, AppStore};

pub fn get_dm_channel_id(a: &str, b: &str) -> String {
    if a <= b {
        format!("dm:{}:{}", a, b)
    } else {
        format!("dm:{}:{}", b, a)
    }
}

#[component]
pub fn PeopleTab(store: AppStore) -> impl IntoView {
    let exec_bulk_handover = move |codes: Vec<String>, from_name: String| {
        if codes.is_empty() {
            return;
        }
        let ok = tc_confirm(&format!(
            "{} üzərindəki bütün {} ədəd avadanlığı bir dəfəlik öz adınıza təhvil almaq istəyirsiniz?",
            from_name,
            codes.len()
        ));
        if !ok {
            return;
        }
        vibrate_action();
        leptos::task::spawn_local(async move {
            let req = BulkHandoverReq {
                item_codes: codes,
                note: String::new(),
            };
            match api_post_json::<BulkHandoverReq, ApiOk>(&store, "/api/action/bulk-handover", &req)
                .await
            {
                Ok(resp) => {
                    tc_trigger_confetti();
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <section id="tab-people" class="tab-pane active">
          <div style="font-size: 13px; color: var(--text-muted); margin-bottom: 12px; font-weight: 600;">
            "👥 Əməkdaşların üzərində olan texnikalar (Əldən-ələ təhvil üçün avadanlığa toxunun):"
          </div>
          <div id="people-container">
            {move || {
                let st = store.app_state.get();
                let me = store.current_user.get();
                let my_id = me.as_ref().map(|u| u.id.clone()).unwrap_or_default();
                let is_viewer = me.as_ref().map(|u| u.role == "VIEWER").unwrap_or(false);

                st.users.into_iter().map(|user| {
                    let user_gear: Vec<_> = st.items.iter()
                        .filter(|i| i.current_holder_id.as_deref() == Some(user.id.as_str()))
                        .cloned()
                        .collect();
                    let is_me = user.id == my_id;
                    let gear_cnt = user_gear.len();
                    let role_cls = format!("u-role-pill {}", get_role_badge_class(&user.role));
                    let role_lbl = if user.role.is_empty() { "OPERATOR".to_string() } else { user.role.clone() };
                    let uid_chat = user.id.clone();
                    let my_id_chat = my_id.clone();
                    let bulk_codes: Vec<String> = user_gear.iter().map(|g| g.code.clone()).collect();
                    let uname_bulk = user.name.clone();

                    view! {
                      <div class="employee-card">
                        <div class="emp-header">
                          <div class="emp-ava">{render_user_avatar(&user.avatar, 36)}</div>
                          <div style="flex:1; min-width:0;">
                            <div class="emp-name">
                              {user.name.clone()}
                              {if is_me { view! { <span style="color:var(--orange); font-size:12px;">" (Siz)"</span> }.into_any() } else { ().into_any() }}
                            </div>
                            <span class=role_cls>{role_lbl}</span>
                          </div>
                          {if !is_me {
                              view! {
                                <button type="button" class="btn-upload-avatar" style="padding:5px 9px; font-size:11px; margin-right:6px;" on:click=move |_| {
                                    let ch = get_dm_channel_id(&my_id_chat, &uid_chat);
                                    store.chat_channel.set(ch);
                                    store.switch_tab(ActiveTab::Chat);
                                    leptos::task::spawn_local(async move {
                                        load_chat_messages(&store, true).await;
                                    });
                                }>"💬 Yaz"</button>
                              }.into_any()
                          } else { ().into_any() }}
                          <div class="emp-gear-count">{format!("{} ədəd", gear_cnt)}</div>
                        </div>

                        <div class="emp-items-grid">
                          {if user_gear.is_empty() {
                              view! { <div style="font-size:12px; color:var(--text-muted); font-style:italic;">"Hazırda üzərində avadanlıq yoxdur"</div> }.into_any()
                          } else {
                              user_gear.into_iter().map(|item| {
                                  let code_row = item.code.clone();
                                  let code_act = item.code.clone();
                                  view! {
                                    <div class="emp-item-row" on:click=move |_| store.active_sheet.set(ActiveSheet::GearDetail(code_row.clone()))>
                                      <span style="font-size:18px;">{render_category_icon(&item.category)}</span>
                                      <div style="flex:1; min-width:0;">
                                        <div style="font-size:13px; font-weight:800; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">
                                          {format!("{} #{}", item.name, item.unit_number)}
                                        </div>
                                        <span style="font-family:monospace; font-size:10px; color:var(--orange);">{item.code.clone()}</span>
                                      </div>
                                      {if is_me {
                                          view! {
                                            <button type="button" class="mg-return-btn" on:click=move |ev| {
                                                ev.stop_propagation();
                                                store.active_sheet.set(ActiveSheet::ReturnItem(code_act.clone()));
                                            }>"↩ Qaytar"</button>
                                          }.into_any()
                                      } else {
                                          view! {
                                            <button type="button" class="btn-transfer-touch" on:click=move |ev| {
                                                ev.stop_propagation();
                                                store.active_sheet.set(ActiveSheet::Transfer(code_act.clone()));
                                            }>"🤝 MƏNƏ KEÇDİ"</button>
                                          }.into_any()
                                      }}
                                    </div>
                                  }
                              }).collect_view().into_any()
                          }}
                        </div>

                        {if !is_me && gear_cnt >= 2 && !is_viewer {
                            view! {
                              <button type="button" class="btn-transfer-touch" style="width:100%; margin:8px 0 0; padding:9px;" on:click=move |_| exec_bulk_handover(bulk_codes.clone(), uname_bulk.clone())>
                                {format!("🤝 Hamısını Təhvil Al ({} ədəd)", gear_cnt)}
                              </button>
                            }.into_any()
                        } else {
                            ().into_any()
                        }}
                      </div>
                    }
                }).collect_view()
            }}
          </div>
        </section>
    }
}
