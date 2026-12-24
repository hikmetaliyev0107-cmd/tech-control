use leptos::prelude::*;
use tech_control_shared::{LoginReq, LoginResponse, UserDto};

use crate::api::{api_post_json, fetch_app_state, fetch_login_users, save_session};
use crate::bridge::{
    get_role_badge_class, tc_get_asset_prefix, trigger_pwa_install, vibrate_action, vibrate_error,
};
use crate::icons::render_user_avatar;
use crate::state::{sleep_ms, AppStore};

#[component]
pub fn SplashScreen(store: AppStore) -> impl IntoView {
    let pending_user = RwSignal::new(Option::<UserDto>::None);
    let pw_input = RwSignal::new(String::new());
    let pw_confirm = RwSignal::new(String::new());
    let show_pw = RwSignal::new(false);
    let submitting = RwSignal::new(false);
    let auto_check_seq = RwSignal::new(0u64);
    let auto_checking = RwSignal::new(false);

    let users_list = Memo::new(move |_| {
        let st = store.app_state.get();
        if !st.users.is_empty() {
            st.users
        } else {
            store.cached_users.get()
        }
    });

    let do_login = move || {
        let Some(user) = pending_user.get_untracked() else {
            return;
        };
        let pw = pw_input.get_untracked().trim().to_string();
        let conf = pw_confirm.get_untracked().trim().to_string();
        if pw.chars().count() < 4 {
            store.show_toast("Şifrə ən azı 4 simvol olmalıdır!", "warn");
            return;
        }
        if !user.has_password && pw != conf {
            store.show_toast("Şifrələr uyğun gəlmir, yenidən yoxlayın!", "error");
            return;
        }
        // Cancel any pending debounced auto-login check
        auto_check_seq.update(|s| *s = s.wrapping_add(1));
        submitting.set(true);
        leptos::task::spawn_local(async move {
            let req = LoginReq {
                user_id: user.id.clone(),
                password: pw,
            };
            match api_post_json::<LoginReq, LoginResponse>(&store, "/api/auth/login", &req).await {
                Ok(resp) => {
                    save_session(&store, &resp.token, &resp.user);
                    if resp.first_setup {
                        store.show_toast("Şifrəniz qorunma altına alındı! 🔒", "success");
                    }
                    let _ = fetch_app_state(&store).await;
                    vibrate_action();
                    pending_user.set(None);
                    pw_input.set(String::new());
                    pw_confirm.set(String::new());
                }
                Err(err) => {
                    vibrate_error();
                    store.show_toast(err, "error");
                }
            }
            submitting.set(false);
        });
    };

    let schedule_auto_login = move |val: String| {
        let Some(user) = pending_user.get_untracked() else {
            return;
        };
        if !user.has_password || submitting.get_untracked() {
            return;
        }
        let trimmed = val.trim().to_string();
        let seq = auto_check_seq.get_untracked().wrapping_add(1);
        auto_check_seq.set(seq);
        if trimmed.chars().count() < 4 {
            return;
        }
        let uid = user.id.clone();
        leptos::task::spawn_local(async move {
            sleep_ms(250).await;
            if auto_check_seq.get_untracked() != seq || submitting.get_untracked() {
                return;
            }
            if store.current_user.get_untracked().is_some() {
                return;
            }
            auto_checking.set(true);
            let req = LoginReq {
                user_id: uid,
                password: trimmed,
            };
            let res = api_post_json::<LoginReq, LoginResponse>(&store, "/api/auth/login", &req).await;
            auto_checking.set(false);
            if let Ok(resp) = res {
                if auto_check_seq.get_untracked() == seq && store.current_user.get_untracked().is_none() {
                    save_session(&store, &resp.token, &resp.user);
                    vibrate_action();
                    pending_user.set(None);
                    pw_input.set(String::new());
                    pw_confirm.set(String::new());
                    let _ = fetch_app_state(&store).await;
                }
            }
        });
    };

    let icon_src = format!("{}icon-192.png", tc_get_asset_prefix());

    view! {
        <div id="splash" class="splash-overlay">
          <div class="splash-box">
            <div class="splash-hero-band">
              <div class="splash-hero-row">
                <div class="splash-icon">
                  <img src=icon_src alt="Tech Control" style="width:100%;height:100%;object-fit:cover;transform:scale(1.18);display:block;"/>
                </div>
                <div class="splash-hero-copy">
                  <div class="splash-live-pill"><span class="live-dot"></span> " CANLI STUDIO ANBARI"</div>
                  <h1 class="splash-title">"TECH CONTROL"</h1>
                  <p class="splash-subtitle">"Avadanlıq və Çəkiliş İdarəetmə Konsolu"</p>
                </div>
              </div>
            </div>

            <div class="splash-body">
              {move || match pending_user.get() {
                  None => view! {
                    <div id="splash-select-step">
                      <div style="font-size: 13px; font-weight: 700; color: var(--text-muted); margin-bottom: 12px; text-align: left;">
                        "Daxil olmaq üçün adınızı seçin:"
                      </div>
                      <div id="splash-users-container" class="splash-users-list">
                        {move || {
                            let list = users_list.get();
                            if list.is_empty() {
                                view! {
                                  <div style="grid-column: 1 / -1; text-align: center; padding: 20px; color: var(--text-muted); font-size: 13px;">
                                    <div style="margin-bottom: 10px;">"⏳ Serverlə əlaqə qurulur..."</div>
                                    <button type="button" class="btn-upload-avatar" on:click=move |_| {
                                        store.show_toast("Server yoxlanılır...", "success");
                                        leptos::task::spawn_local(async move {
                                            let _ = fetch_login_users(&store).await;
                                        });
                                    }>"🔄 Yenidən Yüklə"</button>
                                  </div>
                                }.into_any()
                            } else {
                                list.into_iter().map(|u| {
                                    let u_click = u.clone();
                                    let role_cls = format!("u-role-pill {}", get_role_badge_class(&u.role));
                                    let role_lbl = if u.role.is_empty() { "OPERATOR".to_string() } else { u.role.clone() };
                                    view! {
                                      <div class="user-select-row" on:click=move |_| {
                                          auto_check_seq.update(|s| *s = s.wrapping_add(1));
                                          pw_input.set(String::new());
                                          pw_confirm.set(String::new());
                                          show_pw.set(false);
                                          pending_user.set(Some(u_click.clone()));
                                      }>
                                        {if u.has_password {
                                            view! { <span class="splash-lock-tag" title="Şifrəli hesab">"🔒"</span> }.into_any()
                                        } else {
                                            view! { <span class="splash-lock-tag" title="İlk dəfə şifrə qoyulmalıdır">"🆕"</span> }.into_any()
                                        }}
                                        <div class="u-avatar-badge">{render_user_avatar(&u.avatar, 42)}</div>
                                        <div class="u-crew-name">{u.name.clone()}</div>
                                        <span class=role_cls>{role_lbl}</span>
                                      </div>
                                    }
                                }).collect_view().into_any()
                            }
                        }}
                      </div>
                    </div>
                  }.into_any(),
                  Some(user) => {
                      let role_cls = format!("u-role-pill {}", get_role_badge_class(&user.role));
                      let role_lbl = if user.role.is_empty() { "OPERATOR".to_string() } else { user.role.clone() };
                      let is_first = !user.has_password;
                      let prompt = if is_first {
                          "🛡️ İlk girişdir: özünüz üçün şifrə təyin edin ki, heç kim sizin adınızdan texnika götürə bilməsin:"
                      } else {
                          "🔒 Hesabınıza daxil olmaq üçün şifrənizi yazın:"
                      };
                      let btn_lbl = if is_first { "✅ Şifrəni Qoy və Daxil Ol" } else { "🔓 Daxil Ol" };
                      view! {
                        <div id="splash-auth-box" style="text-align: left; margin-top: 8px;">
                          <div style="display:flex; align-items:center; gap:12px; background:var(--bg-surface); border:1px solid var(--border-color); border-radius:14px; padding:12px; margin-bottom:14px;">
                            <div class="u-avatar-badge" style="width:42px; height:42px; font-size:22px;">{render_user_avatar(&user.avatar, 40)}</div>
                            <div style="flex:1; min-width:0;">
                              <div style="font-weight:900; font-size:15px;">{user.name.clone()}</div>
                              <span class=role_cls style="margin-left:0; display:inline-block; margin-top:3px;">{role_lbl}</span>
                            </div>
                          </div>

                          <div style="font-size:12px; color:var(--text-secondary); margin-bottom:10px; line-height:1.45; font-weight:600;">
                            {prompt}
                          </div>

                          <div style="position:relative; margin-bottom:10px;">
                            <input
                              type=move || if show_pw.get() { "text" } else { "password" }
                              id="auth-password-input"
                              class="search-input"
                              placeholder="Şifrə (ən azı 4 simvol)"
                              style="padding-right:42px;"
                              prop:value=move || pw_input.get()
                              on:input=move |ev| {
                                  let v = event_target_value(&ev);
                                  pw_input.set(v.clone());
                                  schedule_auto_login(v);
                              }
                              on:change=move |ev| {
                                  let v = event_target_value(&ev);
                                  pw_input.set(v.clone());
                                  schedule_auto_login(v);
                              }
                              on:keydown=move |ev| {
                                  if ev.key() == "Enter" { do_login(); }
                              }
                            />
                            <button type="button" on:click=move |_| show_pw.update(|v| *v = !*v) style="position:absolute; right:10px; top:50%; transform:translateY(-50%); background:none; border:none; color:var(--text-muted); font-size:16px; cursor:pointer;">"👁️"</button>
                          </div>

                          {if is_first {
                              view! {
                                <div style="margin-bottom:10px;">
                                  <input
                                    type="password"
                                    id="auth-password-confirm"
                                    class="search-input"
                                    placeholder="Şifrəni təkrar yazın"
                                    prop:value=move || pw_confirm.get()
                                    on:input=move |ev| pw_confirm.set(event_target_value(&ev))
                                    on:keydown=move |ev| {
                                        if ev.key() == "Enter" { do_login(); }
                                    }
                                  />
                                </div>
                              }.into_any()
                          } else {
                              ().into_any()
                          }}

                          <button type="button" class="sheet-btn orange" style="margin-bottom:8px;" disabled=move || submitting.get() on:click=move |_| do_login()>
                            {move || if submitting.get() || auto_checking.get() { "⏳ Yoxlanılır...".to_string() } else { btn_lbl.to_string() }}
                          </button>
                          <button type="button" class="sheet-btn outline" on:click=move |_| {
                              auto_check_seq.update(|s| *s = s.wrapping_add(1));
                              pending_user.set(None);
                          }>"⬅️ Başqa İstifadəçi Seç"</button>
                        </div>
                      }.into_any()
                  }
              }}

              <div id="splash-install-wrap" class=move || if store.is_standalone.get() { "hidden" } else { "" } style="margin-top: 18px; display:flex; flex-direction:column; gap:8px; align-items:center;">
                <button
                  type="button"
                  id="splash-install-btn"
                  class="sheet-btn orange"
                  style=move || if store.install_available.get() { "padding:10px 16px; font-size:13px;" } else { "display:none;" }
                  on:click=move |_| {
                      leptos::task::spawn_local(async move {
                          if trigger_pwa_install().await {
                              store.install_available.set(false);
                              store.show_toast("Tech Control telefonunuza tətbiq kimi quraşdırıldı! 🎉", "success");
                          }
                      });
                  }
                >
                  "📲 Telefonuna Tətbiq Kimi Quraşdır"
                </button>
                <a href="/download" style="color: var(--orange); font-size: 13px; font-weight: 700; text-decoration: none; display:inline-flex; align-items:center; gap:6px;">
                  <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="6" y="2.5" width="12" height="19" rx="2.5"/><path d="M12 8v6"/><path d="m9.5 11.5 2.5 2.5 2.5-2.5"/></svg>
                  <span>"Mobil Tətbiq Quraşdırma Bələdçisi (Android / iOS)"</span>
                </a>
              </div>
            </div>
          </div>
        </div>
    }
}
