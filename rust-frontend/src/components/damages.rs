use leptos::prelude::*;
use tech_control_shared::{ApiOk, ResolveDamageReq};

use crate::api::{api_post_empty, api_post_json, fetch_app_state, media_url};
use crate::bridge::{
    tc_confirm, tc_format_date_az, tc_format_short_datetime_az, tc_trigger_confetti, vibrate_action,
};
use crate::state::{ActiveSheet, AppStore};

#[component]
pub fn DamagesTab(store: AppStore) -> impl IntoView {
    let is_admin = Memo::new(move |_| {
        store
            .current_user
            .get()
            .map(|u| u.role == "ADMIN")
            .unwrap_or(false)
    });

    let resolve_dmg = move |damage_id: String| {
        let Some(u) = store.current_user.get_untracked() else {
            return;
        };
        vibrate_action();
        leptos::task::spawn_local(async move {
            let req = ResolveDamageReq {
                damage_id,
                user_id: u.id,
                note: "Təmir edildi və saz vəziyyətə gətirildi".to_string(),
            };
            match api_post_json::<ResolveDamageReq, ApiOk>(&store, "/api/action/resolve-damage", &req)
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

    let delete_dmg = move |damage_id: String| {
        if !tc_confirm("Təmir olunmuş bu qeydi tarixçədən silmək istədiyinizə əminsiniz?") {
            return;
        }
        leptos::task::spawn_local(async move {
            let enc: String = js_sys::encode_uri_component(&damage_id).into();
            let url = format!("/api/damages/delete/{}", enc);
            match api_post_empty::<ApiOk>(&store, &url).await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    let clear_resolved = move |_| {
        if !tc_confirm("Bütün təmir olunmuş qeydləri tarixçədən birdəfəlik silmək istədiyinizə əminsiniz?") {
            return;
        }
        leptos::task::spawn_local(async move {
            match api_post_empty::<ApiOk>(&store, "/api/damages/clear-resolved").await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <section id="tab-damages" class="tab-pane active">
          <div style="display: flex; justify-content: space-between; align-items: center; gap: 8px; flex-wrap: wrap; margin-bottom: 12px;">
            <div style="font-size: 14px; font-weight: 800;">"⚠️ Zədələr və Texniki Qüsurlar"</div>
            <div style="display: flex; gap: 6px; align-items: center;">
              {move || {
                  let has_res = store.app_state.get().damages.iter().any(|d| d.resolved);
                  if is_admin.get() && has_res {
                      view! {
                        <button type="button" class="btn-upload-avatar" style="padding: 6px 10px; font-size: 11px; color: var(--red);" on:click=clear_resolved>
                          "🧹 Təmir Olunanları Sil"
                        </button>
                      }.into_any()
                  } else {
                      ().into_any()
                  }
              }}
              <button type="button" class="sheet-btn red" style="width: auto; padding: 6px 12px; font-size: 12px; margin: 0;" on:click=move |_| store.active_sheet.set(ActiveSheet::ReportDamage)>
                "+ Qüsur Bildir"
              </button>
            </div>
          </div>

          <div id="damages-container">
            {move || {
                let damages = store.app_state.get().damages;
                let adm = is_admin.get();
                if damages.is_empty() {
                    return view! { <div style="text-align:center; padding:30px; color:var(--text-muted); font-size:13px;">"Qeydə alınmış heç bir zədə yoxdur, bütün texnikalar saz vəziyyətdədir! 🎉"</div> }.into_any();
                }

                damages.into_iter().map(|d| {
                    let is_res = d.resolved;
                    let border_col = if is_res { "var(--border-color)" } else { "rgba(255,77,79,0.35)" };
                    let card_st = format!("background:var(--bg-card); border:1px solid {}; border-radius:16px; padding:14px; margin-bottom:10px;", border_col);
                    let date_fmt = tc_format_short_datetime_az(&d.created_at);
                    let unit_suffix = d.unit_number.map(|n| format!(" #{}", n)).unwrap_or_default();
                    let did_res = d.id.clone();
                    let did_del = d.id.clone();

                    view! {
                      <div style=card_st>
                        <div style="display:flex; justify-content:space-between; align-items:flex-start;">
                          <div>
                            <span style="font-family:monospace; font-weight:900; color:var(--orange); font-size:12px;">{d.item_code.clone()}</span>
                            <span style="font-weight:800; font-size:14px; margin-left:6px;">{format!("{}{}", d.item_name, unit_suffix)}</span>
                          </div>
                          <span class=if is_res { "tag-badge tag-avail" } else { "tag-badge tag-dmg" }>
                            {if is_res { "✅ Təmirli".to_string() } else { d.severity.clone() }}
                          </span>
                        </div>

                        <div style="font-size:13px; color:var(--red); font-weight:600; margin:6px 0;">
                          {format!("\"{}\"", if d.description.is_empty() { "İzahat yoxdur" } else { &d.description })}
                        </div>

                        <div style="font-size:11px; color:var(--text-muted); line-height:1.5;">
                          <div><strong>"👤 Bildirən: "</strong>{d.reported_by_name.clone().unwrap_or_default()}</div>
                          <div><strong>"⚠️ Məsuliyyətli şəxs: "</strong><span style="color:var(--red); font-weight:800;">{d.responsible_user_name.clone().unwrap_or_else(|| "Naməlum".to_string())}</span></div>
                          <div><strong>"🕒 Tarix: "</strong>{date_fmt}</div>
                        </div>

                        {if let Some(pu) = d.photo_url.as_deref().filter(|s| !s.is_empty()) {
                            let src = media_url(pu);
                            view! { <img src=src style="width:100%; max-height:160px; object-fit:cover; border-radius:10px; margin-top:8px;"/> }.into_any()
                        } else {
                            ().into_any()
                        }}

                        {if is_res {
                            let res_by = d.resolved_by.clone().unwrap_or_else(|| "Texnik".to_string());
                            let res_dt = d.resolved_at.as_deref().map(tc_format_date_az).unwrap_or_default();
                            view! {
                              <div style="margin-top:8px; padding:8px 12px; background:var(--green-bg); border:1px solid rgba(0,230,118,0.3); border-radius:10px; font-size:11px; color:var(--green); font-weight:800; display:flex; align-items:center; justify-content:space-between; gap:6px; flex-wrap:wrap;">
                                <span>{format!("✅ Təmir edildi ({} · {})", res_by, res_dt)}</span>
                                {if adm {
                                    view! { <button type="button" class="btn-upload-avatar" style="padding:4px 8px; font-size:11px; color:var(--red); margin-left:8px;" on:click=move |_| delete_dmg(did_del.clone())>"🗑️ Tarixçədən Sil"</button> }.into_any()
                                } else { ().into_any() }}
                              </div>
                            }.into_any()
                        } else {
                            view! {
                              <button type="button" class="sheet-btn green" style="margin-top:10px; padding:10px; font-size:13px;" on:click=move |_| resolve_dmg(did_res.clone())>
                                "✅ TƏMİR OLUNDU / ZƏDƏ HƏLL EDİLDİ"
                              </button>
                            }.into_any()
                        }}
                      </div>
                    }
                }).collect_view().into_any()
            }}
          </div>
        </section>
    }
}
