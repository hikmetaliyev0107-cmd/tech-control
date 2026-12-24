use leptos::prelude::*;
use tech_control_shared::{ApiOk, SendChatReq, SendChatResponse, UploadMediaResponse};
use web_sys::FormData;

use crate::api::{
    api_post_empty, api_post_form, api_post_json, fetch_app_state, load_chat_messages, media_url,
};
use crate::bridge::{
    compress_image_file, file_from_input_ev, first_word, format_bytes, format_duration,
    start_voice_rec, stop_voice_rec, tc_cancel_voice_rec, tc_clear_input_by_id, tc_click_by_id,
    tc_confirm, tc_create_object_url, tc_format_date_az, tc_format_time_az, tc_get_voice_ext,
    tc_open_url, tc_revoke_object_url,
};
use crate::components::people::get_dm_channel_id;
use crate::icons::render_user_avatar;
use crate::state::{sleep_ms, ActiveSheet, AppStore, PendingChatMedia};

#[component]
pub fn ChatTab(store: AppStore) -> impl IntoView {
    let msg_text = RwSignal::new(String::new());
    let sending = RwSignal::new(false);
    let voice_timer_seq = RwSignal::new(0u64);

    let channel_header = Memo::new(move |_| {
        let ch = store.chat_channel.get();
        if ch == "general" {
            return (
                "🌐 Ümumi Komanda Çatı".to_string(),
                "Bütün studiya heyəti ilə canlı yazışma".to_string(),
            );
        }
        if ch.starts_with("dm:") {
            let parts: Vec<&str> = ch.split(':').collect();
            let my_id = store.current_user.get().map(|u| u.id).unwrap_or_default();
            if parts.len() == 3 {
                let other_id = if parts[1] == my_id { parts[2] } else { parts[1] };
                if let Some(other) = store
                    .app_state
                    .get()
                    .users
                    .into_iter()
                    .find(|u| u.id == other_id)
                {
                    let role = if other.role.is_empty() {
                        "OPERATOR".to_string()
                    } else {
                        other.role
                    };
                    return (
                        format!("💬 {}", other.name),
                        format!("{} ilə şəxsi yazışma", role),
                    );
                }
            }
            return ("💬 Şəxsi Söhbət".to_string(), "Şəxsi kanal".to_string());
        }
        ("🌐 Ümumi Komanda Çatı".to_string(), "Canlı kanal".to_string())
    });

    let clear_attachments = move || {
        if let Some(pm) = store.pending_chat_media.get_untracked() {
            tc_revoke_object_url(&pm.preview_url);
        }
        store.pending_chat_media.set(None);
        store.pending_chat_gear.set(None);
        for id in [
            "chat-photo-input",
            "chat-video-input",
            "chat-audio-input",
            "chat-file-input",
        ] {
            tc_clear_input_by_id(id);
        }
    };

    let on_file_picked = move |ev: web_sys::Event, kind: &'static str| {
        let Some(file) = file_from_input_ev(&ev) else {
            return;
        };
        let sz = file.size() as usize;
        if sz > 35 * 1024 * 1024 {
            store.show_toast("Fayl ölçüsü 35 MB-dan kiçik olmalıdır", "warn");
            return;
        }
        let name = file.name();
        let blob: web_sys::Blob = file.into();
        let prev = tc_create_object_url(&blob);
        if let Some(old) = store.pending_chat_media.get_untracked() {
            tc_revoke_object_url(&old.preview_url);
        }
        store.pending_chat_media.set(Some(PendingChatMedia {
            blob,
            kind: kind.to_string(),
            name: if name.is_empty() { "fayl".to_string() } else { name },
            size: sz,
            preview_url: prev,
        }));
    };

    let send_msg = move || {
        if store.current_user.get_untracked().is_none() {
            return;
        }
        let text = msg_text.get_untracked().trim().to_string();
        let pm = store.pending_chat_media.get_untracked();
        let pg = store.pending_chat_gear.get_untracked();
        if text.is_empty() && pm.is_none() && pg.is_none() {
            store.show_toast("Mesaj yazın və ya fayl/media seçin", "warn");
            return;
        }
        sending.set(true);
        leptos::task::spawn_local(async move {
            let mut media_url: Option<String> = None;
            let mut media_type: Option<String> = None;
            let mut file_name: Option<String> = None;
            let mut file_size: i64 = 0;

            if let Some(media) = pm {
                let upload_blob = if media.kind == "image" {
                    if let Ok(file_ref) = wasm_bindgen::JsCast::dyn_into::<web_sys::File>(media.blob.clone()) {
                        compress_image_file(&file_ref, 1280).await
                    } else {
                        media.blob.clone()
                    }
                } else {
                    media.blob.clone()
                };
                let Ok(fd) = FormData::new() else {
                    sending.set(false);
                    return;
                };
                let _ = fd.append_with_blob_and_filename("file", &upload_blob, &media.name);
                let _ = fd.append_with_str("kind_hint", &media.kind);
                match api_post_form::<UploadMediaResponse>(&store, "/api/upload-media", &fd).await {
                    Ok(up) => {
                        media_url = Some(up.url);
                        media_type = Some(up.media_type);
                        file_name = Some(up.file_name);
                        file_size = up.file_size as i64;
                    }
                    Err(e) => {
                        store.show_toast(format!("Xəta: {}", e), "error");
                        sending.set(false);
                        return;
                    }
                }
            }

            let req = SendChatReq {
                channel: store.chat_channel.get_untracked(),
                message: text,
                photo_url: if media_type.as_deref() == Some("image") {
                    media_url.clone()
                } else {
                    None
                },
                media_type,
                media_url,
                file_name,
                file_size,
                duration_sec: 0,
                item_code: pg.as_ref().map(|g| g.code.clone()),
                item_name: pg.as_ref().map(|g| g.name.clone()),
            };

            match api_post_json::<SendChatReq, SendChatResponse>(&store, "/api/chat/send", &req).await {
                Ok(_) => {
                    msg_text.set(String::new());
                    clear_attachments();
                    load_chat_messages(&store, true).await;
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(format!("Xəta: {}", e), "error"),
            }
            sending.set(false);
        });
    };

    let begin_voice = move |_| {
        store.chat_attach_open.set(false);
        leptos::task::spawn_local(async move {
            let res = start_voice_rec().await;
            match res.as_str() {
                "OK" => {
                    store.voice_rec_seconds.set(0);
                    store.voice_rec_active.set(true);
                    let seq = voice_timer_seq.get_untracked() + 1;
                    voice_timer_seq.set(seq);
                    while store.voice_rec_active.get_untracked()
                        && voice_timer_seq.get_untracked() == seq
                    {
                        sleep_ms(1000).await;
                        if store.voice_rec_active.get_untracked()
                            && voice_timer_seq.get_untracked() == seq
                        {
                            store.voice_rec_seconds.update(|s| *s += 1);
                        }
                    }
                }
                "UNAVAILABLE" => tc_click_by_id("chat-audio-input"),
                _ => {
                    store.show_toast("Mikrofona icazə verilmədi — fayldan audio seçə bilərsiniz", "warn");
                    tc_click_by_id("chat-audio-input");
                }
            }
        });
    };

    let cancel_voice = move |_| {
        tc_cancel_voice_rec();
        store.voice_rec_active.set(false);
        store.voice_rec_seconds.set(0);
    };

    let finish_and_send_voice = move |_| {
        let dur = store.voice_rec_seconds.get_untracked().max(1);
        store.voice_rec_active.set(false);
        store.voice_rec_seconds.set(0);
        leptos::task::spawn_local(async move {
            let Some(blob) = stop_voice_rec().await else {
                return;
            };
            if (blob.size() as usize) < 200 {
                return;
            }
            let ext = tc_get_voice_ext();
            let fname = format!("voice_{}{}", crate::bridge::now_millis(), ext);
            let Ok(fd) = FormData::new() else {
                return;
            };
            let _ = fd.append_with_blob_and_filename("file", &blob, &fname);
            let _ = fd.append_with_str("kind_hint", "voice");
            match api_post_form::<UploadMediaResponse>(&store, "/api/upload-media", &fd).await {
                Ok(up) => {
                    let req = SendChatReq {
                        channel: store.chat_channel.get_untracked(),
                        message: String::new(),
                        photo_url: None,
                        media_type: Some("voice".to_string()),
                        media_url: Some(up.url),
                        file_name: Some(up.file_name),
                        file_size: up.file_size as i64,
                        duration_sec: dur,
                        item_code: None,
                        item_name: None,
                    };
                    match api_post_json::<SendChatReq, SendChatResponse>(&store, "/api/chat/send", &req).await {
                        Ok(_) => {
                            load_chat_messages(&store, true).await;
                            let _ = fetch_app_state(&store).await;
                        }
                        Err(e) => store.show_toast(format!("Xəta: {}", e), "error"),
                    }
                }
                Err(e) => store.show_toast(format!("Xəta: {}", e), "error"),
            }
        });
    };

    let del_msg = move |msg_id: String| {
        if !tc_confirm("Bu mesajı silmək istədiyinizə əminsiniz?") {
            return;
        }
        leptos::task::spawn_local(async move {
            let enc: String = js_sys::encode_uri_component(&msg_id).into();
            let url = format!("/api/chat/delete/{}", enc);
            match api_post_empty::<ApiOk>(&store, &url).await {
                Ok(_) => {
                    load_chat_messages(&store, false).await;
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(format!("Xəta: {}", e), "error"),
            }
        });
    };

    let has_content = Memo::new(move |_| {
        !msg_text.get().trim().is_empty()
            || store.pending_chat_media.get().is_some()
            || store.pending_chat_gear.get().is_some()
    });

    view! {
        <section id="tab-chat" class="tab-pane active">
          <div class="chat-shell">
            <div class="chat-top-bar">
              <div>
                <div id="chat-channel-title" style="font-size: 15px; font-weight: 900;">{move || channel_header.get().0}</div>
                <div id="chat-channel-sub" style="font-size: 11px; color: var(--text-muted); font-weight: 600;">{move || channel_header.get().1}</div>
              </div>
              <button type="button" class="btn-upload-avatar" style="padding: 6px 10px; font-size: 11px;" on:click=move |_| {
                  store.show_toast("Yenilənir...", "success");
                  leptos::task::spawn_local(async move {
                      load_chat_messages(&store, true).await;
                      let _ = fetch_app_state(&store).await;
                      store.show_toast("Çat yeniləndi ✅", "success");
                  });
              }>"🔄 Yenilə"</button>
            </div>

            <div id="chat-channels-bar" class="chat-channels-bar">
              {move || {
                  let st = store.app_state.get();
                  let Some(me) = store.current_user.get() else {
                      return ().into_any();
                  };
                  let active_ch = store.chat_channel.get();
                  let meta_map = store.chat_channels_meta.get();
                  let seen = store.seen_map.get();

                  let gen_meta = meta_map.get("general");
                  let gen_unread = gen_meta
                      .and_then(|m| m.last_id.as_deref())
                      .map(|lid| !lid.is_empty() && seen.get("general").map(String::as_str) != Some(lid) && active_ch != "general")
                      .unwrap_or(false);
                  let gen_cnt_lbl = gen_meta.filter(|m| m.count > 0).map(|m| format!(" ({})", m.count)).unwrap_or_default();

                  let mut pills = Vec::new();
                  pills.push(view! {
                      <button type="button" class=if active_ch == "general" { "chat-ch-pill active" } else { "chat-ch-pill" } on:click=move |_| {
                          store.chat_channel.set("general".to_string());
                          leptos::task::spawn_local(async move { load_chat_messages(&store, true).await; });
                      }>
                        {format!("🌐 Ümumi{}", gen_cnt_lbl)}
                        {if gen_unread { view! { <span class="chat-ch-dot"></span> }.into_any() } else { ().into_any() }}
                      </button>
                  }.into_any());

                  for u in st.users {
                      if u.id == me.id { continue; }
                      let ch = get_dm_channel_id(&me.id, &u.id);
                      let ch_click = ch.clone();
                      let unread = meta_map.get(&ch)
                          .and_then(|m| m.last_id.as_deref())
                          .map(|lid| !lid.is_empty() && seen.get(&ch).map(String::as_str) != Some(lid) && active_ch != ch)
                          .unwrap_or(false);
                      pills.push(view! {
                          <button type="button" class=if active_ch == ch { "chat-ch-pill active" } else { "chat-ch-pill" } on:click=move |_| {
                              store.chat_channel.set(ch_click.clone());
                              leptos::task::spawn_local(async move { load_chat_messages(&store, true).await; });
                          }>
                            <span>{render_user_avatar(&u.avatar, 16)}</span>
                            <span>{first_word(&u.name)}</span>
                            {if unread { view! { <span class="chat-ch-dot"></span> }.into_any() } else { ().into_any() }}
                          </button>
                      }.into_any());
                  }
                  pills.collect_view().into_any()
              }}
            </div>

            <div id="chat-messages-box" class="chat-messages-box">
              {move || {
                  let msgs = store.chat_messages.get();
                  let Some(me) = store.current_user.get() else {
                      return ().into_any();
                  };
                  if msgs.is_empty() {
                      return view! {
                        <div style="text-align:center; padding:36px 16px; color:var(--text-muted); font-size:13px;">
                          <div style="font-size:28px; margin-bottom:6px;">"💬"</div>
                          "Hələlik mesaj yoxdur. İlk mesajı siz yazın!"
                        </div>
                      }.into_any();
                  }
                  let is_admin = me.role == "ADMIN";
                  msgs.into_iter().map(|m| {
                      let is_mine = m.sender_id == me.id;
                      let can_del = is_mine || is_admin;
                      let time_str = tc_format_time_az(&m.created_at);
                      let date_str = tc_format_date_az(&m.created_at);
                      let raw_url = m.media_url.clone().or_else(|| m.photo_url.clone()).unwrap_or_default();
                      let m_url = if raw_url.is_empty() { String::new() } else { media_url(&raw_url) };
                      let m_type = m.media_type.clone().unwrap_or_else(|| if m.photo_url.is_some() { "image".to_string() } else { String::new() });
                      let mid_del = m.id.clone();

                      view! {
                        <div class=if is_mine { "chat-msg-row mine" } else { "chat-msg-row theirs" }>
                          <div class="chat-msg-ava">{render_user_avatar(&m.sender_avatar, 30)}</div>
                          <div class="chat-bubble">
                            <div class="chat-msg-meta">
                              <span>{m.sender_name.clone()}</span>
                              <span>{format!("· {}", m.sender_role)}</span>
                            </div>

                            {if !m.message.is_empty() {
                                view! { <div class="chat-msg-text">{m.message.clone()}</div> }.into_any()
                            } else { ().into_any() }}

                            {if !m_url.is_empty() {
                                match m_type.as_str() {
                                    "video" => view! { <video src=m_url class="chat-video-player" controls=true playsinline=true preload="metadata"></video> }.into_any(),
                                    "voice" => view! {
                                        <div style="display:flex; align-items:center; gap:4px; margin-top:4px;">
                                          <audio src=m_url class="chat-audio-player" controls=true preload="metadata"></audio>
                                          {if m.duration_sec > 0 { view! { <span style="font-size:10px; opacity:0.8; margin-left:4px;">{format!("🎤 {}", format_duration(m.duration_sec))}</span> }.into_any() } else { ().into_any() }}
                                        </div>
                                    }.into_any(),
                                    "file" => {
                                        let fn_lbl = m.file_name.clone().unwrap_or_else(|| "Sənəd".to_string());
                                        let fn_dl = fn_lbl.clone();
                                        let sz_lbl = if m.file_size > 0 { format!("Yüklə · {}", format_bytes(m.file_size)) } else { "Yüklə".to_string() };
                                        view! {
                                          <a href=m_url download=fn_dl target="_blank" class="chat-doc-card">
                                            <span style="font-size:20px;">"📄"</span>
                                            <div style="min-width:0; flex:1;">
                                              <div style="font-size:12px; font-weight:800; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">{fn_lbl}</div>
                                              <div style="font-size:10px; opacity:0.8;">{sz_lbl}</div>
                                            </div>
                                            <span>"⬇"</span>
                                          </a>
                                        }.into_any()
                                    }
                                    _ => {
                                        let u_open = m_url.clone();
                                        view! { <img src=m_url class="chat-photo-img" alt="şəkil" on:click=move |_| tc_open_url(&u_open)/> }.into_any()
                                    }
                                }
                            } else { ().into_any() }}

                            {if let Some(icode) = m.item_code.clone() {
                                let iname = m.item_name.clone().unwrap_or_else(|| icode.clone());
                                let ic_open = icode.clone();
                                view! {
                                  <div class="chat-gear-tag" on:click=move |_| store.active_sheet.set(ActiveSheet::GearDetail(ic_open.clone()))>
                                    {format!("📦 {} · ", iname)}
                                    <span style="font-family:monospace;">{icode}</span>
                                  </div>
                                }.into_any()
                            } else { ().into_any() }}

                            <div class="chat-msg-time">
                              <span>{format!("{} {}", date_str, time_str)}</span>
                              {if can_del {
                                  view! { <button type="button" class="chat-del-btn" on:click=move |_| del_msg(mid_del.clone()) title="Mesajı sil">"🗑️"</button> }.into_any()
                              } else { ().into_any() }}
                            </div>
                          </div>
                        </div>
                      }
                  }).collect_view().into_any()
              }}
            </div>

            {move || {
                let pm = store.pending_chat_media.get();
                let pg = store.pending_chat_gear.get();
                if pm.is_none() && pg.is_none() {
                    return ().into_any();
                }
                view! {
                  <div id="chat-attach-preview" class="chat-attach-preview">
                    <div style="display:flex; align-items:center; gap:8px; flex:1; flex-wrap:wrap;">
                      {pm.map(|m| {
                          match m.kind.as_str() {
                              "image" => view! { <><img src=m.preview_url style="width:36px; height:36px; border-radius:8px; object-fit:cover;"/><span>" 📷 Şəkil hazır"</span></> }.into_any(),
                              "video" => view! { <span>{format!("🎥 {} ({})", m.name, format_bytes(m.size as i64))}</span> }.into_any(),
                              "voice" => view! { <span>{format!("🎵 {}", m.name)}</span> }.into_any(),
                              _ => view! { <span>{format!("📄 {} ({})", m.name, format_bytes(m.size as i64))}</span> }.into_any(),
                          }
                      })}
                      {pg.map(|g| view! { <span>{format!("📦 {} ({})", g.name, g.code)}</span> })}
                    </div>
                    <button type="button" class="btn-upload-avatar" style="padding:3px 8px; font-size:11px;" on:click=move |_| clear_attachments()>"✕ Ləğv et"</button>
                  </div>
                }.into_any()
            }}

            <div id="chat-attach-menu" class=move || if store.chat_attach_open.get() { "chat-attach-menu" } else { "chat-attach-menu hidden" }>
              <button type="button" on:click=move |_| { store.chat_attach_open.set(false); tc_click_by_id("chat-photo-input"); }><span>"📷"</span><span>"Şəkil"</span></button>
              <button type="button" on:click=move |_| { store.chat_attach_open.set(false); tc_click_by_id("chat-video-input"); }><span>"🎥"</span><span>"Video"</span></button>
              <button type="button" on:click=move |_| { store.chat_attach_open.set(false); tc_click_by_id("chat-file-input"); }><span>"📄"</span><span>"Sənəd / Fayl"</span></button>
              <button type="button" on:click=move |_| { store.chat_attach_open.set(false); tc_click_by_id("chat-audio-input"); }><span>"🎵"</span><span>"Audio Fayl"</span></button>
              <button type="button" on:click=move |_| { store.chat_attach_open.set(false); store.active_sheet.set(ActiveSheet::ChatGearPicker); }><span>"📦"</span><span>"Avadanlıq"</span></button>
            </div>

            <div id="chat-rec-bar" class=move || if store.voice_rec_active.get() { "chat-rec-bar" } else { "chat-rec-bar hidden" }>
              <div style="display:flex; align-items:center; gap:8px; font-weight:800; font-size:13px; color:var(--red);">
                <span class="rec-pulse-dot"></span>
                <span>"Səs yazılır... " <span id="chat-rec-timer">{move || format_duration(store.voice_rec_seconds.get())}</span></span>
              </div>
              <div style="display:flex; gap:6px; align-items:center;">
                <button type="button" class="btn-upload-avatar" style="padding:6px 10px; font-size:11px;" on:click=cancel_voice>"🗑️ Ləğv"</button>
                <button type="button" class="chat-send-btn" style="width:auto; padding:0 12px; border-radius:14px; font-size:12px;" on:click=finish_and_send_voice>"➤ Göndər"</button>
              </div>
            </div>

            <div id="chat-composer-row" class=move || if store.voice_rec_active.get() { "chat-composer hidden" } else { "chat-composer" }>
              <input type="file" id="chat-photo-input" accept="image/*" class="hidden" on:change=move |ev| on_file_picked(ev, "image")/>
              <input type="file" id="chat-video-input" accept="video/*" class="hidden" on:change=move |ev| on_file_picked(ev, "video")/>
              <input type="file" id="chat-audio-input" accept="audio/*" class="hidden" on:change=move |ev| on_file_picked(ev, "voice")/>
              <input type="file" id="chat-file-input" class="hidden" on:change=move |ev| on_file_picked(ev, "file")/>

              <button type="button" class="chat-tool-btn" title="Fayl / Video / Şəkil əlavə et" aria-label="Fayl əlavə et" on:click=move |_| store.chat_attach_open.update(|v| *v = !*v)>
                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"/></svg>
              </button>
              <button type="button" class="chat-tool-btn" title="Avadanlıq əlavə et" aria-label="Avadanlıq əlavə et" on:click=move |_| store.active_sheet.set(ActiveSheet::ChatGearPicker)>
                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/></svg>
              </button>
              <input
                type="text"
                id="chat-message-input"
                class="chat-text-input"
                placeholder="Mesaj yazın..."
                maxlength="1500"
                prop:value=move || msg_text.get()
                on:input=move |ev| msg_text.set(event_target_value(&ev))
                on:keydown=move |ev| {
                    if ev.key() == "Enter" && !ev.shift_key() {
                        ev.prevent_default();
                        send_msg();
                    }
                }
              />
              <button type="button" id="chat-voice-btn" class=move || if has_content.get() { "chat-tool-btn hidden" } else { "chat-tool-btn" } title="Səsli mesaj yaz" aria-label="Səsli mesaj yaz" on:click=begin_voice>
                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" y1="19" x2="12" y2="22"/></svg>
              </button>
              <button type="button" id="chat-send-btn" class=move || if has_content.get() { "chat-send-btn" } else { "chat-send-btn hidden" } disabled=move || sending.get() title="Göndər" aria-label="Göndər" on:click=move |_| send_msg()>
                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="m22 2-7 20-4-9-9-4Z"/><path d="M22 2 11 13"/></svg>
              </button>
            </div>
          </div>
        </section>
    }
}
