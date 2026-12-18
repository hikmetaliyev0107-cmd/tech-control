use leptos::prelude::*;
use tech_control_shared::{ApiOk, KitCheckoutReq, KitDto};

use crate::api::{api_post_empty, api_post_json, fetch_app_state};
use crate::bridge::{tc_confirm, tc_trigger_confetti, vibrate_action, vibrate_error};
use crate::state::{ActiveSheet, AppStore};

pub fn held_kit_units_count(store: &AppStore, kit: &KitDto) -> usize {
    let Some(u) = store.current_user.get_untracked() else {
        return 0;
    };
    let needle = format!("({})", kit.name);
    store
        .app_state
        .get_untracked()
        .items
        .iter()
        .filter(|i| {
            i.current_holder_id.as_deref() == Some(u.id.as_str())
                && (i.active_kit_id.as_deref() == Some(kit.id.as_str())
                    || i.last_action_by
                        .as_deref()
                        .map(|s| s.contains(&needle))
                        .unwrap_or(false))
        })
        .count()
}

#[component]
pub fn KitsTab(store: AppStore) -> impl IntoView {
    let is_admin = Memo::new(move |_| {
        store
            .current_user
            .get()
            .map(|u| u.role == "ADMIN")
            .unwrap_or(false)
    });
    let can_modify = Memo::new(move |_| {
        store
            .current_user
            .get()
            .map(|u| u.role != "VIEWER")
            .unwrap_or(false)
    });

    let grab_kit = move |kit_id: String| {
        let Some(u) = store.current_user.get_untracked() else {
            return;
        };
        if u.role == "VIEWER" {
            store.show_toast("Viewer rejimindəsiniz — dəst götürmək icazəniz yoxdur", "warn");
            return;
        }
        vibrate_action();
        leptos::task::spawn_local(async move {
            let req = KitCheckoutReq {
                kit_id,
                user_id: u.id,
            };
            match api_post_json::<KitCheckoutReq, ApiOk>(&store, "/api/action/kit/checkout", &req)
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

    let delete_kit = move |kit_id: String, kit_name: String| {
        if !tc_confirm(&format!("'{}' dəstini silmək istədiyinizə əminsiniz?", kit_name)) {
            return;
        }
        leptos::task::spawn_local(async move {
            let url = format!("/api/kits/delete/{}", kit_id);
            match api_post_empty::<ApiOk>(&store, &url).await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <section id="tab-kits" class="tab-pane active">
          <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px;">
            <div style="font-size: 14px; font-weight: 800;">"🎒 Hazır Çəkiliş Paketləri"</div>
            {move || if is_admin.get() {
                view! {
                  <button id="btn-admin-add-kit" type="button" class="sheet-btn orange" style="width: auto; padding: 6px 12px; font-size: 12px; margin: 0;" on:click=move |_| {
                      store.kit_builder_selected.set(Vec::new());
                      store.active_sheet.set(ActiveSheet::CreateKit);
                  }>
                    "+ Yeni Dəst Yarat"
                  </button>
                }.into_any()
            } else {
                ().into_any()
            }}
          </div>

          <div id="kits-container">
            {move || {
                let st = store.app_state.get();
                let my_id = store.current_user.get().map(|u| u.id).unwrap_or_default();
                let adm = is_admin.get();
                let can_mod = can_modify.get();

                if st.kits.is_empty() {
                    return view! { <div style="text-align:center; padding:30px; color:var(--text-muted); font-size:13px;">"Hələlik heç bir dəst yaradılmayıb"</div> }.into_any();
                }

                st.kits.into_iter().map(|kit| {
                    let needle = format!("({})", kit.name);
                    let my_cnt = st.items.iter().filter(|i| {
                        i.current_holder_id.as_deref() == Some(my_id.as_str())
                            && (i.active_kit_id.as_deref() == Some(kit.id.as_str())
                                || i.last_action_by.as_deref().map(|s| s.contains(&needle)).unwrap_or(false))
                    }).count();

                    let kid_ret = kit.id.clone();
                    let kid_grab = kit.id.clone();
                    let kid_add = kit.id.clone();
                    let kid_del = kit.id.clone();
                    let kname_del = kit.name.clone();
                    let missing_details = kit.missing_items.iter()
                        .map(|m| format!("{} (lazım: {}, anbarda: {})", m.model, m.needed, m.available))
                        .collect::<Vec<_>>()
                        .join(", ");

                    view! {
                      <div class="kit-card">
                        <div class="kit-header-row">
                          <div class="kit-header" style="margin-bottom:0; flex:1;">
                            <div class="kit-icon">{if kit.icon.is_empty() { "🎒".to_string() } else { kit.icon.clone() }}</div>
                            <div>
                              <div class="kit-title">{kit.name.clone()}</div>
                              <div class="kit-desc">{kit.description.clone()}</div>
                            </div>
                          </div>
                          <div style="display:flex; gap:6px; align-items:center;">
                            {if can_mod {
                                view! {
                                  <button type="button" class="kit-add-btn" on:click=move |_| store.active_sheet.set(ActiveSheet::KitAddItem(kid_add.clone()))>"➕ Əlavə Et"</button>
                                }.into_any()
                            } else { ().into_any() }}
                            {if adm {
                                view! {
                                  <button type="button" class="btn-upload-avatar" style="padding:5px 8px; font-size:11px; color:var(--red);" title="Dəsti Sil" on:click=move |_| delete_kit(kid_del.clone(), kname_del.clone())>"🗑️"</button>
                                }.into_any()
                            } else { ().into_any() }}
                          </div>
                        </div>

                        <div class="kit-components" style="margin-top:10px;">
                          {kit.items.into_iter().map(|ki| {
                              view! { <span class="kit-pill">{format!("{}× {}", ki.quantity, ki.model_name)}</span> }
                          }).collect_view()}
                        </div>

                        {if my_cnt > 0 {
                            view! {
                              <button type="button" class="kit-btn-grab" style="background:linear-gradient(135deg,#10b981,#059669); color:white; box-shadow:0 5px 18px var(--green-glow); margin-bottom:6px;" on:click=move |_| store.active_sheet.set(ActiveSheet::KitReturn(kid_ret.clone()))>
                                {format!("↩️ DƏSTİ QAYTAR ({} ədəd)", my_cnt)}
                              </button>
                            }.into_any()
                        } else { ().into_any() }}

                        {if kit.is_available {
                            view! {
                              <button type="button" class="kit-btn-grab ready" on:click=move |_| grab_kit(kid_grab.clone())>
                                "🎒 DƏSTİ 1 TOXUNUŞLA GÖTÜR"
                              </button>
                            }.into_any()
                        } else if my_cnt == 0 {
                            let md = missing_details.clone();
                            view! {
                              <button type="button" class="kit-btn-grab missing" on:click=move |_| {
                                  vibrate_error();
                                  store.show_toast(format!("Diqqət! Dəst natamamdır: {}", md), "error");
                              }>
                                "⚠️ DƏST NATAMAMDIR (Çatışmayan var)"
                              </button>
                            }.into_any()
                        } else { ().into_any() }}
                      </div>
                    }
                }).collect_view().into_any()
            }}
          </div>
        </section>
    }
}
