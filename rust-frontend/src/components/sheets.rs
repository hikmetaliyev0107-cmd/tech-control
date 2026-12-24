use std::collections::{BTreeMap, HashSet};

use leptos::prelude::*;
use tech_control_shared::{
    AdminResetPasswordReq, ApiOk, BulkCheckoutReq, BulkReturnReq, ChangePasswordReq, CheckoutReq,
    CreateItemReq, CreateKitReq, HandoverReq, HistoryDto, ItemDto, ItemHistoryResponse,
    KitAddItemsReq, KitItemDto, KitRemoveItemReq, KitReturnReq, ReturnReq, UpdateUsersReq,
    UploadPhotoResponse, UserUpdateEntry,
};
use web_sys::{Blob, FormData};

use crate::api::{
    api_get, api_post_empty, api_post_form, api_post_json, fetch_app_state, force_relogin,
    get_auth_token,
};
use crate::bridge::{
    compress_image_file, file_from_input_ev, ls_set, score_prefix_match, tc_apply_theme,
    tc_click_by_id, tc_confirm, tc_create_object_url, tc_format_date_az, tc_format_time_az,
    tc_revoke_object_url, tc_trigger_confetti, vibrate_action, vibrate_short,
};
use crate::components::admin::render_history_action_label;
use crate::components::catalog::grab_one_item;
use crate::components::kits::held_kit_units_count;
use crate::icons::{render_category_icon, render_user_avatar, role_options, AVATAR_PRESETS, CATEGORIES};
use crate::state::{ActiveSheet, ActiveTab, AppStore, PendingChatGear};

#[derive(Clone)]
struct PickerModel {
    name: String,
    code: String,
    category: String,
    count: usize,
}

fn grouped_models_for_picker(items: &[ItemDto], query: &str, cat: &str) -> Vec<PickerModel> {
    let mut map: BTreeMap<String, PickerModel> = BTreeMap::new();
    for it in items {
        if cat != "all" && it.category != cat {
            continue;
        }
        let entry = map.entry(it.name.clone()).or_insert_with(|| PickerModel {
            name: it.name.clone(),
            code: it.code.clone(),
            category: it.category.clone(),
            count: 0,
        });
        entry.count += 1;
    }
    let q = query.trim();
    if q.is_empty() {
        return map.into_values().collect();
    }
    let mut scored: Vec<(u8, PickerModel)> = map
        .into_values()
        .filter_map(|m| {
            let s = score_prefix_match(&m.name, &m.code, q);
            if s > 0 { Some((s, m)) } else { None }
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().map(|(_, m)| m).collect()
}

#[component]
pub fn SheetsHost(store: AppStore) -> impl IntoView {
    view! {
        {move || match store.active_sheet.get() {
            ActiveSheet::None => ().into_any(),
            ActiveSheet::ReturnItem(code) => view! { <ReturnItemSheet store=store code=code/> }.into_any(),
            ActiveSheet::BulkReturn => view! { <BulkReturnSheet store=store/> }.into_any(),
            ActiveSheet::Transfer(code) => view! { <TransferSheet store=store code=code/> }.into_any(),
            ActiveSheet::ReportDamage => view! { <ReportDamageSheet store=store/> }.into_any(),
            ActiveSheet::CreateKit => view! { <CreateKitSheet store=store/> }.into_any(),
            ActiveSheet::AddGear => view! { <AddGearSheet store=store/> }.into_any(),
            ActiveSheet::GearDetail(code) => view! { <GearDetailSheet store=store code=code/> }.into_any(),
            ActiveSheet::ManageGear => view! { <ManageGearSheet store=store/> }.into_any(),
            ActiveSheet::Profile => view! { <ProfileSheet store=store/> }.into_any(),
            ActiveSheet::EditUsers => view! { <EditUsersSheet store=store/> }.into_any(),
            ActiveSheet::ChatGearPicker => view! { <ChatGearPickerSheet store=store/> }.into_any(),
            ActiveSheet::KitReturn(kit_id) => view! { <KitReturnSheet store=store kit_id=kit_id/> }.into_any(),
            ActiveSheet::KitAddItem(kit_id) => view! { <KitAddItemSheet store=store kit_id=kit_id/> }.into_any(),
            ActiveSheet::MobileMore => view! { <MobileMoreSheet store=store/> }.into_any(),
            ActiveSheet::ConfirmCheckout(code) => view! { <ConfirmCheckoutSheet store=store code=code/> }.into_any(),
            ActiveSheet::ConfirmBulkCheckout(codes) => view! { <ConfirmBulkCheckoutSheet store=store codes=codes/> }.into_any(),
        }}
    }
}

#[component]
fn ReturnItemSheet(store: AppStore, code: String) -> impl IntoView {
    let item = store
        .app_state
        .get_untracked()
        .items
        .into_iter()
        .find(|i| i.code == code);
    let Some(item) = item else {
        store.close_sheets();
        return ().into_any();
    };
    let default_studio = item
        .home_location
        .clone()
        .unwrap_or_else(|| "s1".to_string());
    let studio_id = RwSignal::new(default_studio.clone());
    let studios = store.app_state.get_untracked().studios;
    let item_code = item.code.clone();
    let title_str = format!("{} #{} ({})", item.name, item.unit_number, item.code);

    let submit = move |_| {
        let Some(u) = store.current_user.get_untracked() else {
            return;
        };
        let sid = studio_id.get_untracked();
        let ic = item_code.clone();
        vibrate_action();
        store.close_sheets();
        leptos::task::spawn_local(async move {
            let req = ReturnReq {
                item_code: ic,
                user_id: u.id,
                studio_id: sid,
                condition_status: "good".to_string(),
                damage_note: String::new(),
                damage_photo_url: None,
            };
            match api_post_json::<ReturnReq, ApiOk>(&store, "/api/action/return", &req).await {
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
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 6px;">"📦 Avadanlığı Qaytar"</div>
            <p style="font-size: 13px; color: var(--text-secondary); margin-bottom: 14px;">
              <strong>{title_str}</strong>" avadanlığını təhvil vermək istəyirsiniz?"
            </p>
            <div style="margin-bottom: 14px;">
              <label style="display: block; font-size: 11px; font-weight: 800; color: var(--text-muted); text-transform: uppercase; margin-bottom: 6px;">
                "Təhvil verilən məkan:"
              </label>
              <select
                style="width:100%; padding:12px; background:var(--bg-card); border:1px solid var(--border-color); border-radius:12px; color:var(--text-primary); font-size:14px; outline:none;"
                on:change=move |ev| studio_id.set(event_target_value(&ev))
              >
                {studios.into_iter().map(|s| {
                    let is_home = s.id == default_studio;
                    let lbl = if is_home { format!("{} (Əsas Məkanı)", s.name) } else { s.name };
                    view! { <option value=s.id selected=is_home>{lbl}</option> }
                }).collect_view()}
              </select>
            </div>
            <button type="button" class="sheet-btn green" on:click=submit>"✅ Bəli, Qaytar"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn BulkReturnSheet(store: AppStore) -> impl IntoView {
    let my_id = store
        .current_user
        .get_untracked()
        .map(|u| u.id)
        .unwrap_or_default();
    let my_items: Vec<ItemDto> = store
        .app_state
        .get_untracked()
        .items
        .into_iter()
        .filter(|i| i.current_holder_id.as_deref() == Some(my_id.as_str()))
        .collect();

    if my_items.is_empty() {
        store.show_toast("Üzərinizdə qaytarılacaq avadanlıq yoxdur", "warn");
        store.close_sheets();
        return ().into_any();
    }

    let initial_set: HashSet<String> = my_items.iter().map(|i| i.code.clone()).collect();
    let all_codes = initial_set.clone();
    let selected = RwSignal::new(initial_set);
    let studio_id = RwSignal::new("s1".to_string());
    let studios = store.app_state.get_untracked().studios;

    let toggle_all = move |_| {
        let cur = selected.get_untracked();
        if cur.len() == all_codes.len() {
            selected.set(HashSet::new());
        } else {
            selected.set(all_codes.clone());
        }
    };

    let submit = move |_| {
        let codes: Vec<String> = selected.get_untracked().into_iter().collect();
        if codes.is_empty() {
            store.show_toast("Qaytarmaq üçün ən azı 1 avadanlıq seçin", "warn");
            return;
        }
        let sid = studio_id.get_untracked();
        vibrate_action();
        store.close_sheets();
        leptos::task::spawn_local(async move {
            let req = BulkReturnReq {
                item_codes: codes,
                studio_id: sid,
                note: String::new(),
            };
            match api_post_json::<BulkReturnReq, ApiOk>(&store, "/api/action/bulk-return", &req).await {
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
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:10px;">
              <div style="font-size: 17px; font-weight: 900;">"↩️ Hamısını Birdəfəlik Qaytar"</div>
              <button type="button" class="btn-upload-avatar" on:click=toggle_all>"Hamısını Seç / Ləğv"</button>
            </div>
            <p style="font-size: 12px; color: var(--text-secondary); margin-bottom: 10px;">
              "Qaytarmaq istədiyiniz avadanlıqları seçin və məkanı təyin edin:"
            </p>
            <div style="max-height: 36vh; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; margin-bottom: 12px;">
              {my_items.into_iter().map(|it| {
                  let c1 = it.code.clone();
                  let c2 = it.code.clone();
                  view! {
                    <label class="bulk-ret-row">
                      <input
                        type="checkbox"
                        prop:checked=move || selected.get().contains(&c1)
                        on:change=move |_| selected.update(|s| {
                            if !s.remove(&c2) { s.insert(c2.clone()); }
                        })
                      />
                      <span style="font-size:18px;">{render_category_icon(&it.category)}</span>
                      <div style="flex:1; min-width:0;">
                        <div style="font-size:13px; font-weight:800; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">{format!("{} #{:02}", it.name, it.unit_number)}</div>
                        <span class="gr-code-pill">{it.code.clone()}</span>
                      </div>
                    </label>
                  }
              }).collect_view()}
            </div>
            <div style="margin-bottom: 14px;">
              <label style="display: block; font-size: 11px; font-weight: 800; color: var(--text-muted); text-transform: uppercase; margin-bottom: 6px;">
                "Təhvil verilən məkan:"
              </label>
              <select
                style="width:100%; padding:12px; background:var(--bg-card); border:1px solid var(--border-color); border-radius:12px; color:var(--text-primary); font-size:14px; outline:none;"
                on:change=move |ev| studio_id.set(event_target_value(&ev))
              >
                {studios.into_iter().map(|s| {
                    let is_s1 = s.id == "s1";
                    view! { <option value=s.id selected=is_s1>{s.name}</option> }
                }).collect_view()}
              </select>
            </div>
            <button type="button" class="sheet-btn green" on:click=submit>"✅ Seçilənləri Təhvil Ver"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn TransferSheet(store: AppStore, code: String) -> impl IntoView {
    if store.current_user.get_untracked().map(|u| u.role == "VIEWER").unwrap_or(false) {
        store.show_toast("Viewer rejimindəsiniz — təhvil almaq icazəniz yoxdur", "warn");
        store.close_sheets();
        return ().into_any();
    }
    let st = store.app_state.get_untracked();
    let Some(item) = st.items.into_iter().find(|i| i.code == code) else {
        store.close_sheets();
        return ().into_any();
    };
    let prev_owner = item
        .current_holder_id
        .as_ref()
        .and_then(|hid| st.users.iter().find(|u| &u.id == hid))
        .map(|u| u.name.clone())
        .unwrap_or_else(|| "Naməlum".to_string());

    let defect_open = RwSignal::new(false);
    let defect_desc = RwSignal::new(String::new());
    let defect_blob = RwSignal::new_local(Option::<Blob>::None);
    let defect_preview = RwSignal::new(String::new());
    let item_code = item.code.clone();

    let on_photo = move |ev: web_sys::Event| {
        let Some(file) = file_from_input_ev(&ev) else {
            return;
        };
        leptos::task::spawn_local(async move {
            let compressed = compress_image_file(&file, 1280).await;
            let url = tc_create_object_url(&compressed);
            let old = defect_preview.get_untracked();
            if !old.is_empty() {
                tc_revoke_object_url(&old);
            }
            defect_preview.set(url);
            defect_blob.set(Some(compressed));
            store.show_toast("📷 Zədə şəkli əlavə edildi", "success");
        });
    };

    let submit_handover = move |is_clean: bool| {
        let Some(u) = store.current_user.get_untracked() else {
            return;
        };
        let note = if is_clean {
            String::new()
        } else {
            defect_desc.get_untracked().trim().to_string()
        };
        let blob_opt = if is_clean { None } else { defect_blob.get_untracked() };
        if !is_clean && note.is_empty() && blob_opt.is_none() {
            store.show_toast("Zəhmət olmasa zədə şəklini çəkin və ya qeyd yazın", "warn");
            return;
        }
        let ic = item_code.clone();
        vibrate_action();
        store.close_sheets();
        leptos::task::spawn_local(async move {
            let mut photo_url: Option<String> = None;
            if let Some(blob) = blob_opt {
                if let Ok(fd) = FormData::new() {
                    let _ = fd.append_with_blob_and_filename("file", &blob, "defect.jpg");
                    match api_post_form::<UploadPhotoResponse>(&store, "/api/upload-photo", &fd).await {
                        Ok(up) => photo_url = Some(up.url),
                        Err(e) => {
                            store.show_toast(e, "error");
                            return;
                        }
                    }
                }
            }
            let req = HandoverReq {
                item_code: ic,
                from_user_id: None,
                to_user_id: u.id,
                condition_confirmed: is_clean,
                damage_note: note,
                damage_photo_url: photo_url,
            };
            match api_post_json::<HandoverReq, ApiOk>(&store, "/api/action/handover", &req).await {
                Ok(resp) => {
                    if is_clean {
                        tc_trigger_confetti();
                    }
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };
    let submit_clean = submit_handover.clone();
    let submit_defect = submit_handover;

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 4px;">"🤝 Əldən-ələ Təhvil Al"</div>
            <div style="font-size: 14px; font-weight: 700; color: var(--orange); margin-bottom: 12px;">
              {format!("{} #{} ({})", item.name, item.unit_number, item.code)}
            </div>
            <div style="background: var(--bg-card); border-radius: 12px; padding: 12px; margin-bottom: 14px; font-size: 13px; line-height: 1.5;">
              <div><strong>"👤 Əvvəlki Sahibi: "</strong><span style="color:var(--orange); font-weight:800;">{prev_owner}</span></div>
              <div><strong>"🛡️ Texniki Vəziyyət: "</strong><span>{if item.condition == "good" { "✅ Sağlam" } else { "⚠️ Qüsur var" }}</span></div>
            </div>

            <button type="button" class="sheet-btn orange" on:click=move |_| submit_clean(true)>"🤝 SALAMAT TƏHVİL ALDIM"</button>
            <button type="button" class="sheet-btn outline" style="color: var(--red); border-color: rgba(255, 77, 79, 0.4);" on:click=move |_| defect_open.update(|v| *v = !*v)>
              "⚠️ Zədə / Qüsur Var (Şəkillə Sübut Et)"
            </button>

            <div class=move || if defect_open.get() { "" } else { "hidden" } style="margin-top: 12px; border-top: 1px solid var(--border-color); padding-top: 12px;">
              <input type="file" id="transfer-defect-camera" accept="image/*" capture="environment" style="display:none;" on:change=on_photo/>
              <input type="file" id="transfer-defect-file" accept="image/*" style="display:none;" on:change=on_photo/>
              <div on:click=move |_| tc_click_by_id("transfer-defect-file") style="width:100%; height:110px; background:var(--bg-card); border:2px dashed var(--border-color); border-radius:12px; display:flex; align-items:center; justify-content:center; cursor:pointer; overflow:hidden; position:relative; margin-bottom:8px;">
                {move || {
                    let prev = defect_preview.get();
                    if prev.is_empty() {
                        view! { <span style="font-size:13px; color:var(--text-muted);">"🖼️ Zədə şəkli əlavə et"</span> }.into_any()
                    } else {
                        view! { <img src=prev style="width:100%; height:100%; object-fit:cover; display:block;"/> }.into_any()
                    }
                }}
              </div>
              <div style="display:flex; gap:8px; margin-bottom:8px;">
                <button type="button" class="btn-upload-avatar" style="flex:1; padding:8px; font-size:12px;" on:click=move |_| tc_click_by_id("transfer-defect-camera")>"📷 Şəkil Çək"</button>
                <button type="button" class="btn-upload-avatar" style="flex:1; padding:8px; font-size:12px;" on:click=move |_| tc_click_by_id("transfer-defect-file")>"🖼️ Qalereyadan Seç"</button>
              </div>
              <input type="text" class="search-input" style="padding:10px 14px; margin-bottom:8px;" placeholder="Zədə haqqında qeyd (ekranda cızıq var və s.)..."
                prop:value=move || defect_desc.get() on:input=move |ev| defect_desc.set(event_target_value(&ev))/>
              <button type="button" class="sheet-btn red" on:click=move |_| submit_defect(false)>"⚠️ Zədəli Təhvil Aldım (Məsuliyyət Əvvəlki Sahibdə Qalsın)"</button>
            </div>
            <button type="button" class="sheet-btn outline" style="margin-top: 6px;" on:click=move |_| store.close_sheets()>"Bağla"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn ReportDamageSheet(store: AppStore) -> impl IntoView {
    let items = store.app_state.get_untracked().items;
    let first_code = items.first().map(|i| i.code.clone()).unwrap_or_default();
    let sel_code = RwSignal::new(first_code);
    let severity = RwSignal::new("Yüngül Cızıq".to_string());
    let desc = RwSignal::new(String::new());
    let dmg_blob = RwSignal::new_local(Option::<Blob>::None);
    let dmg_prev = RwSignal::new(String::new());

    let on_photo = move |ev: web_sys::Event| {
        let Some(file) = file_from_input_ev(&ev) else {
            return;
        };
        leptos::task::spawn_local(async move {
            let compressed = compress_image_file(&file, 1280).await;
            let url = tc_create_object_url(&compressed);
            let old = dmg_prev.get_untracked();
            if !old.is_empty() {
                tc_revoke_object_url(&old);
            }
            dmg_prev.set(url);
            dmg_blob.set(Some(compressed));
            store.show_toast("📷 Zədə şəkli seçildi", "success");
        });
    };

    let submit = move |_| {
        let d = desc.get_untracked().trim().to_string();
        let b_opt = dmg_blob.get_untracked();
        if d.is_empty() && b_opt.is_none() {
            store.show_toast("Zəhmət olmasa zədə şəklini çəkin və ya təsvir edin", "warn");
            return;
        }
        let Ok(fd) = FormData::new() else {
            return;
        };
        let _ = fd.append_with_str("item_code", &sel_code.get_untracked());
        let uid = store.current_user.get_untracked().map(|u| u.id).unwrap_or_else(|| "u1".to_string());
        let _ = fd.append_with_str("user_id", &uid);
        let _ = fd.append_with_str("severity", &severity.get_untracked());
        let _ = fd.append_with_str("description", if d.is_empty() { "Zədə qeydə alındı" } else { &d });
        if let Some(blob) = b_opt {
            let _ = fd.append_with_blob_and_filename("photo", &blob, "dmg.jpg");
        }
        vibrate_action();
        store.close_sheets();
        leptos::task::spawn_local(async move {
            match api_post_form::<ApiOk>(&store, "/api/action/report-damage", &fd).await {
                Ok(_) => {
                    store.show_toast("Zədə aktı rəsmi olaraq qeydə alındı!", "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 12px;">"🚨 Zədə / Qüsur Bildir"</div>
            <div style="margin-bottom: 10px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Avadanlıq"</label>
              <select style="width:100%; padding:12px; background:var(--bg-card); border:1px solid var(--border-color); border-radius:12px; color:var(--text-primary); font-size:14px; outline:none;"
                on:change=move |ev| sel_code.set(event_target_value(&ev))>
                {items.into_iter().map(|i| {
                    let lbl = format!("{} — {} #{}", i.code, i.name, i.unit_number);
                    view! { <option value=i.code>{lbl}</option> }
                }).collect_view()}
              </select>
            </div>
            <div style="margin-bottom: 10px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Zədənin Dərəcəsi"</label>
              <select style="width:100%; padding:12px; background:var(--bg-card); border:1px solid var(--border-color); border-radius:12px; color:var(--text-primary); font-size:14px; outline:none;"
                on:change=move |ev| severity.set(event_target_value(&ev))>
                <option value="Yüngül Cızıq">"Yüngül Cızıq / Kosmetik"</option>
                <option value="Orta Nasazlıq">"Orta Nasazlıq (İşləyir)"</option>
                <option value="Ciddi Sınıq">"Ciddi Sınıq / İşləmir"</option>
              </select>
            </div>
            <div style="margin-bottom: 10px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Zədənin Şəkli (Kamera və ya Qalereya)"</label>
              <input type="file" id="dmg-report-camera" accept="image/*" capture="environment" style="display:none;" on:change=on_photo/>
              <input type="file" id="dmg-report-file" accept="image/*" style="display:none;" on:change=on_photo/>
              <div on:click=move |_| tc_click_by_id("dmg-report-file") style="width:100%; height:110px; background:var(--bg-card); border:2px dashed var(--border-color); border-radius:12px; display:flex; align-items:center; justify-content:center; cursor:pointer; overflow:hidden; position:relative; margin-bottom:8px;">
                {move || {
                    let prev = dmg_prev.get();
                    if prev.is_empty() {
                        view! { <span style="font-size:13px; color:var(--text-muted);">"🖼️ Şəkil əlavə etmək üçün aşağıdan seçin"</span> }.into_any()
                    } else {
                        view! { <img src=prev style="width:100%; height:100%; object-fit:cover; display:block;"/> }.into_any()
                    }
                }}
              </div>
              <div style="display:flex; gap:8px;">
                <button type="button" class="btn-upload-avatar" style="flex:1; padding:8px; font-size:12px;" on:click=move |_| tc_click_by_id("dmg-report-camera")>"📷 Şəkil Çək"</button>
                <button type="button" class="btn-upload-avatar" style="flex:1; padding:8px; font-size:12px;" on:click=move |_| tc_click_by_id("dmg-report-file")>"🖼️ Qalereyadan Seç"</button>
              </div>
            </div>
            <div style="margin-bottom: 14px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"İzahat / Qeyd"</label>
              <textarea class="search-input" style="height:70px; padding:10px;" placeholder="Zədə necə aşkarlandı?"
                prop:value=move || desc.get() on:input=move |ev| desc.set(event_target_value(&ev))></textarea>
            </div>
            <button type="button" class="sheet-btn red" on:click=submit>"⚠️ Qüsur Aktını Qeyd Et"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn CreateKitSheet(store: AppStore) -> impl IntoView {
    let kit_name = RwSignal::new(String::new());
    let kit_desc = RwSignal::new(String::new());
    let search = RwSignal::new(String::new());
    let cat = RwSignal::new("all".to_string());

    let save = move |_| {
        let name = kit_name.get_untracked().trim().to_string();
        if name.is_empty() {
            store.show_toast("Zəhmət olmasa dəstin adını yazın", "warn");
            return;
        }
        let selected = store.kit_builder_selected.get_untracked();
        if selected.is_empty() {
            store.show_toast("Dəstə ən azı 1 avadanlıq əlavə edin", "warn");
            return;
        }
        let uid = store.current_user.get_untracked().map(|u| u.id).unwrap_or_default();
        let desc = kit_desc.get_untracked().trim().to_string();
        store.close_sheets();
        leptos::task::spawn_local(async move {
            let req = CreateKitReq {
                name,
                description: desc,
                icon: "🎒".to_string(),
                user_id: uid,
                items: selected,
            };
            match api_post_json::<CreateKitReq, ApiOk>(&store, "/api/kits/create", &req).await {
                Ok(_) => {
                    store.show_toast("Dəst uğurla yaradıldı!", "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 12px;">"🎒 Yeni Çəkiliş Dəsti Yarat"</div>
            <div style="margin-bottom: 10px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Dəstin Adı"</label>
              <input type="text" class="search-input" placeholder="Məsələn: Standart Çəkiliş Paketi"
                prop:value=move || kit_name.get() on:input=move |ev| kit_name.set(event_target_value(&ev))/>
            </div>
            <div style="margin-bottom: 10px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Təsviri"</label>
              <input type="text" class="search-input" placeholder="Sony FX3 + 24-70mm + Batareyalar..."
                prop:value=move || kit_desc.get() on:input=move |ev| kit_desc.set(event_target_value(&ev))/>
            </div>
            <div style="margin-bottom: 12px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:6px;">"Seçilmiş avadanlıqlar"</label>
              <div style="display:flex; flex-direction:column; gap:6px; max-height:130px; overflow-y:auto; margin-bottom:10px;">
                {move || {
                    let sel = store.kit_builder_selected.get();
                    if sel.is_empty() {
                        return view! { <div style="font-size:12px; color:var(--text-muted); padding:8px 10px; background:var(--bg-slot); border-radius:10px;">"Aşağıdakı siyahıdan dəstə əlavə etmək üçün avadanlıqlara toxunun"</div> }.into_any();
                    }
                    sel.into_iter().enumerate().map(|(idx, it)| {
                        view! {
                          <div class="kit-selected-row">
                            <div style="flex:1; min-width:0; font-size:13px; font-weight:700; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">{it.model_name}</div>
                            <div class="kit-qty-stepper">
                              <button type="button" on:click=move |_| store.kit_builder_selected.update(|v| if let Some(r) = v.get_mut(idx) { r.quantity = (r.quantity - 1).max(1); })>"−"</button>
                              <span class="mono">{it.quantity}</span>
                              <button type="button" on:click=move |_| store.kit_builder_selected.update(|v| if let Some(r) = v.get_mut(idx) { r.quantity += 1; })>"+"</button>
                            </div>
                            <button type="button" style="background:transparent; border:none; color:var(--red); font-size:15px; font-weight:800; cursor:pointer; padding:4px;"
                              on:click=move |_| store.kit_builder_selected.update(|v| { if idx < v.len() { v.remove(idx); } })>"✕"</button>
                          </div>
                        }
                    }).collect_view().into_any()
                }}
              </div>

              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:6px;">"Axtar və əlavə et"</label>
              <div class="search-wrapper" style="margin-bottom:8px;">
                <span class="search-icon-pos" aria-hidden="true"><svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg></span>
                <input type="text" class="search-input" placeholder="Model axtar (fx3, godox, softbox)..."
                  prop:value=move || search.get() on:input=move |ev| search.set(event_target_value(&ev))/>
              </div>

              <div class="chip-scroll" style="padding-bottom:8px;">
                {move || {
                    let items = store.app_state.get().items;
                    let cur_cat = cat.get();
                    let mut chips = vec![view! {
                        <div class=if cur_cat == "all" { "filter-chip active" } else { "filter-chip" } style="padding:6px 11px; font-size:11px;" on:click=move |_| cat.set("all".to_string())>"Hamısı"</div>
                    }.into_any()];
                    for c in CATEGORIES {
                        if items.iter().any(|i| i.category == c) {
                            chips.push(view! {
                                <div class=if cur_cat == c { "filter-chip active" } else { "filter-chip" } style="padding:6px 11px; font-size:11px;" on:click=move |_| cat.set(c.to_string())>{c}</div>
                            }.into_any());
                        }
                    }
                    chips.collect_view()
                }}
              </div>

              <div class="kit-picker-list">
                {move || {
                    let items = store.app_state.get().items;
                    let models = grouped_models_for_picker(&items, &search.get(), &cat.get());
                    let cur_sel = store.kit_builder_selected.get();
                    if models.is_empty() {
                        return view! { <div style="text-align:center; padding:18px; color:var(--text-muted); font-size:12px;">"Uyğun model tapılmadı"</div> }.into_any();
                    }
                    models.into_iter().map(|m| {
                        let qty_sel = cur_sel.iter().find(|x| x.model_name == m.name).map(|x| x.quantity).unwrap_or(0);
                        let m_name = m.name.clone();
                        let m_cat = m.category.clone();
                        let row_cls = if qty_sel > 0 { "kit-picker-row selected" } else { "kit-picker-row" };
                        view! {
                          <div class=row_cls on:click=move |_| {
                              store.kit_builder_selected.update(|v| {
                                  if let Some(ex) = v.iter_mut().find(|x| x.model_name == m_name) {
                                      ex.quantity += 1;
                                  } else {
                                      v.push(KitItemDto { category: m_cat.clone(), model_name: m_name.clone(), quantity: 1 });
                                  }
                              });
                          }>
                            <div class="kit-picker-icon">{render_category_icon(&m.category)}</div>
                            <div style="flex:1; min-width:0;">
                              <div style="font-size:13px; font-weight:700; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">{m.name}</div>
                              <div style="font-size:11px; color:var(--text-muted);">{format!("{} · {} ədəd", m.category, m.count)}</div>
                            </div>
                            {if qty_sel > 0 {
                                view! { <span class="tag-badge tag-avail">{format!("{}× seçilib", qty_sel)}</span> }.into_any()
                            } else {
                                view! { <span class="kit-picker-add-pill">"+ Əlavə et"</span> }.into_any()
                            }}
                          </div>
                        }
                    }).collect_view().into_any()
                }}
              </div>
            </div>
            <button type="button" class="sheet-btn orange" on:click=save>"💾 Dəsti Yarat"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn KitReturnSheet(store: AppStore, kit_id: String) -> impl IntoView {
    let st = store.app_state.get_untracked();
    let Some(kit) = st.kits.into_iter().find(|k| k.id == kit_id) else {
        store.close_sheets();
        return ().into_any();
    };
    let cnt = held_kit_units_count(&store, &kit);
    if cnt == 0 {
        store.show_toast("Bu dəst üzrə üzərinizdə aktiv avadanlıq tapılmadı", "warn");
        store.close_sheets();
        return ().into_any();
    }
    let studio_id = RwSignal::new("s1".to_string());
    let studios = st.studios;
    let kid = kit.id.clone();

    let submit = move |_| {
        let sid = studio_id.get_untracked();
        let k = kid.clone();
        vibrate_action();
        store.close_sheets();
        leptos::task::spawn_local(async move {
            let req = KitReturnReq {
                kit_id: k,
                studio_id: sid,
                note: String::new(),
            };
            match api_post_json::<KitReturnReq, ApiOk>(&store, "/api/action/kit/return", &req).await {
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
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 6px;">"🎒 Dəsti Birdəfəlik Qaytar"</div>
            <p style="font-size: 13px; color: var(--text-secondary); margin-bottom: 14px;">
              <strong>{kit.name}</strong>{format!(" dəstindəki bütün {} ədəd avadanlığı təhvil vermək istəyirsiniz?", cnt)}
            </p>
            <div style="margin-bottom: 14px;">
              <label style="display: block; font-size: 11px; font-weight: 800; color: var(--text-muted); text-transform: uppercase; margin-bottom: 6px;">
                "Təhvil verilən məkan:"
              </label>
              <select style="width:100%; padding:12px; background:var(--bg-card); border:1px solid var(--border-color); border-radius:12px; color:var(--text-primary); font-size:14px; outline:none;"
                on:change=move |ev| studio_id.set(event_target_value(&ev))>
                {studios.into_iter().map(|s| {
                    let is_s1 = s.id == "s1";
                    view! { <option value=s.id selected=is_s1>{s.name}</option> }
                }).collect_view()}
              </select>
            </div>
            <button type="button" class="sheet-btn green" on:click=submit>"✅ Bütün Dəsti Qaytar"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn KitAddItemSheet(store: AppStore, kit_id: String) -> impl IntoView {
    let search = RwSignal::new(String::new());
    let cat = RwSignal::new("all".to_string());
    let first_model = grouped_models_for_picker(&store.app_state.get_untracked().items, "", "all")
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_default();
    let sel_model = RwSignal::new(first_model);
    let qty_str = RwSignal::new("1".to_string());

    let kit_id_add = kit_id.clone();
    let kit_id_rem = kit_id.clone();
    let kit_id_view = kit_id.clone();

    let save_add = move |_| {
        let model = sel_model.get_untracked();
        if model.is_empty() {
            return;
        }
        let qty = qty_str.get_untracked().trim().parse::<i64>().unwrap_or(1).max(1);
        let category = store
            .app_state
            .get_untracked()
            .items
            .into_iter()
            .find(|i| i.name == model)
            .map(|i| i.category)
            .unwrap_or_else(|| "Digər avadanlıqlar".to_string());
        let kid = kit_id_add.clone();
        leptos::task::spawn_local(async move {
            let enc: String = js_sys::encode_uri_component(&kid).into();
            let url = format!("/api/kits/{}/add-items", enc);
            let req = KitAddItemsReq {
                items: vec![KitItemDto {
                    category,
                    model_name: model,
                    quantity: qty,
                }],
            };
            match api_post_json::<KitAddItemsReq, ApiOk>(&store, &url, &req).await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    let rem_item = move |kid: String, model_name: String| {
        leptos::task::spawn_local(async move {
            let enc: String = js_sys::encode_uri_component(&kid).into();
            let url = format!("/api/kits/{}/remove-item", enc);
            let req = KitRemoveItemReq { model_name };
            match api_post_json::<KitRemoveItemReq, ApiOk>(&store, &url, &req).await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 4px;">"➕ Dəstə Avadanlıq Əlavə Et"</div>
            {move || {
                let st = store.app_state.get();
                let Some(kit) = st.kits.iter().find(|k| k.id == kit_id_view).cloned() else {
                    return view! { <div style="color:var(--text-muted); font-size:13px;">"Dəst tapılmadı"</div> }.into_any();
                };
                view! {
                  <>
                    <div style="font-size: 13px; font-weight: 800; color: var(--orange); margin-bottom: 12px;">
                      {format!("{} {}", if kit.icon.is_empty() { "🎒" } else { &kit.icon }, kit.name)}
                    </div>
                    <div style="font-size: 11px; font-weight: 800; color: var(--text-muted); text-transform: uppercase; margin-bottom: 6px;">"Hazırkı tərkib:"</div>
                    <div style="display:flex; flex-wrap:wrap; gap:6px; margin-bottom:14px;">
                      {if kit.items.is_empty() {
                          view! { <span style="font-size:12px; color:var(--text-muted);">"Hələlik boşdur"</span> }.into_any()
                      } else {
                          kit.items.into_iter().map(|ki| {
                              let mn = ki.model_name.clone();
                              let kid_r = kit_id_rem.clone();
                              let lbl = format!("{}× {}", ki.quantity, ki.model_name);
                              view! {
                                <span class="kit-pill" style="display:inline-flex; align-items:center; gap:6px;">
                                  <span>{lbl}</span>
                                  <button type="button" style="background:none; border:none; color:var(--red); font-weight:900; cursor:pointer; padding:0;" title="Dəstdən çıxar"
                                    on:click=move |_| rem_item(kid_r.clone(), mn.clone())>"✕"</button>
                                </span>
                              }
                          }).collect_view().into_any()
                      }}
                    </div>
                  </>
                }.into_any()
            }}

            <div style="font-size: 11px; font-weight: 800; color: var(--text-muted); text-transform: uppercase; margin-bottom: 6px;">"Yeni avadanlıq axtar və seç:"</div>
            <div style="display:flex; gap:8px; align-items:center; margin-bottom:8px;">
              <div class="search-wrapper" style="flex:1; margin-bottom:0;">
                <span class="search-icon-pos" aria-hidden="true"><svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg></span>
                <input type="text" class="search-input" placeholder="Model axtar (fx3, godox, softbox)..."
                  prop:value=move || search.get() on:input=move |ev| search.set(event_target_value(&ev))/>
              </div>
              <input type="number" class="search-input" min="1" title="Say" style="width:72px; padding:11px 10px; margin:0; text-align:center;"
                prop:value=move || qty_str.get() on:input=move |ev| qty_str.set(event_target_value(&ev))/>
            </div>

            <div class="chip-scroll" style="padding-bottom:8px;">
              {move || {
                  let items = store.app_state.get().items;
                  let cur_cat = cat.get();
                  let mut chips = vec![view! {
                      <div class=if cur_cat == "all" { "filter-chip active" } else { "filter-chip" } style="padding:6px 11px; font-size:11px;" on:click=move |_| cat.set("all".to_string())>"Hamısı"</div>
                  }.into_any()];
                  for c in CATEGORIES {
                      if items.iter().any(|i| i.category == c) {
                          chips.push(view! {
                              <div class=if cur_cat == c { "filter-chip active" } else { "filter-chip" } style="padding:6px 11px; font-size:11px;" on:click=move |_| cat.set(c.to_string())>{c}</div>
                          }.into_any());
                      }
                  }
                  chips.collect_view()
              }}
            </div>

            <div class="kit-picker-list" style="margin-bottom:12px;">
              {move || {
                  let items = store.app_state.get().items;
                  let models = grouped_models_for_picker(&items, &search.get(), &cat.get());
                  let cur = sel_model.get();
                  if models.is_empty() {
                      return view! { <div style="text-align:center; padding:18px; color:var(--text-muted); font-size:12px;">"Uyğun model tapılmadı"</div> }.into_any();
                  }
                  models.into_iter().map(|m| {
                      let is_sel = cur == m.name;
                      let mn = m.name.clone();
                      view! {
                        <div class=if is_sel { "kit-picker-row selected" } else { "kit-picker-row" } on:click=move |_| sel_model.set(mn.clone())>
                          <div class="kit-picker-icon">{render_category_icon(&m.category)}</div>
                          <div style="flex:1; min-width:0;">
                            <div style="font-size:13px; font-weight:700; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">{m.name}</div>
                            <div style="font-size:11px; color:var(--text-muted);">{format!("{} · {} ədəd", m.category, m.count)}</div>
                          </div>
                          {if is_sel {
                              view! { <span class="tag-badge tag-avail">"Seçildi"</span> }.into_any()
                          } else {
                              view! { <span class="tag-badge" style="background:var(--bg-slot);">{format!("{} ədəd", m.count)}</span> }.into_any()
                          }}
                        </div>
                      }
                  }).collect_view().into_any()
              }}
            </div>

            <button type="button" class="sheet-btn orange" on:click=save_add>"✅ Dəstə Əlavə Et"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Bağla"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn AddGearSheet(store: AppStore) -> impl IntoView {
    let cat = RwSignal::new("Kameralar".to_string());
    let name = RwSignal::new(String::new());
    let prefix = RwSignal::new(String::new());
    let count_str = RwSignal::new("1".to_string());

    let save = move |_| {
        let n = name.get_untracked().trim().to_string();
        let p = prefix.get_untracked().trim().to_uppercase();
        if n.is_empty() || p.is_empty() {
            store.show_toast("Model və kod prefiksini qeyd edin", "warn");
            return;
        }
        let cnt = count_str.get_untracked().trim().parse::<i64>().unwrap_or(1).max(1);
        let c = cat.get_untracked();
        let uid = store.current_user.get_untracked().map(|u| u.id).unwrap_or_default();
        store.close_sheets();
        leptos::task::spawn_local(async move {
            let req = CreateItemReq {
                category: c,
                name: n,
                code_prefix: p,
                count: cnt,
                home_location: "s1".to_string(),
                is_stationary: false,
                note: String::new(),
                user_id: uid,
            };
            match api_post_json::<CreateItemReq, ApiOk>(&store, "/api/items/create", &req).await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 12px;">"➕ Yeni Avadanlıq Əlavə Et"</div>
            <div style="margin-bottom: 10px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Kateqoriya"</label>
              <select style="width:100%; padding:12px; background:var(--bg-card); border:1px solid var(--border-color); border-radius:12px; color:var(--text-primary); font-size:14px; outline:none;"
                on:change=move |ev| cat.set(event_target_value(&ev))>
                {CATEGORIES.into_iter().map(|c| view! { <option value=c>{c}</option> }).collect_view()}
              </select>
            </div>
            <div style="margin-bottom: 10px;">
              <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Model / Avadanlığın Adı"</label>
              <input type="text" class="search-input" placeholder="Məsələn: Sony FX3"
                prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev))/>
            </div>
            <div style="display:flex; gap:10px; margin-bottom: 10px;">
              <div style="flex:1;">
                <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Kod Prefiksi"</label>
                <input type="text" class="search-input" placeholder="CAM-FX3"
                  prop:value=move || prefix.get() on:input=move |ev| prefix.set(event_target_value(&ev))/>
              </div>
              <div style="width:90px;">
                <label style="display:block; font-size:11px; font-weight:800; color:var(--text-muted); text-transform:uppercase; margin-bottom:4px;">"Sayı"</label>
                <input type="number" class="search-input" min="1"
                  prop:value=move || count_str.get() on:input=move |ev| count_str.set(event_target_value(&ev))/>
              </div>
            </div>
            <button type="button" class="sheet-btn orange" on:click=save>"💾 Avadanlıqları Bazaya Əlavə Et"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}

pub fn delete_gear_item_action(store: AppStore, item_code: String, display_name: String, close_after: bool) {
    let ok = tc_confirm(&format!(
        "DİQQƏT: '{}' avadanlığını bazadan birdəfəlik silmək istədiyinizə əminsiniz?\n\nBu əməliyyat geri qaytarıla bilməz!",
        display_name
    ));
    if !ok {
        return;
    }
    let uid = store.current_user.get_untracked().map(|u| u.id).unwrap_or_default();
    if close_after {
        store.close_sheets();
    }
    leptos::task::spawn_local(async move {
        let enc_c: String = js_sys::encode_uri_component(&item_code).into();
        let enc_u: String = js_sys::encode_uri_component(&uid).into();
        let url = format!("/api/items/delete/{}?user_id={}", enc_c, enc_u);
        match api_post_empty::<ApiOk>(&store, &url).await {
            Ok(resp) => {
                store.show_toast(resp.message, "success");
                let _ = fetch_app_state(&store).await;
            }
            Err(e) => store.show_toast(format!("Xəta: {}", e), "error"),
        }
    });
}

#[component]
fn GearDetailSheet(store: AppStore, code: String) -> impl IntoView {
    let st = store.app_state.get_untracked();
    let Some(item) = st.items.into_iter().find(|i| i.code == code) else {
        store.close_sheets();
        return ().into_any();
    };
    let me = store.current_user.get_untracked();
    let is_admin = me.as_ref().map(|u| u.role == "ADMIN").unwrap_or(false);
    let is_avail = item.status == "available";
    let is_mine = me.as_ref().map(|u| item.current_holder_id.as_deref() == Some(u.id.as_str())).unwrap_or(false);
    let holder_name = item
        .current_holder_id
        .as_ref()
        .and_then(|hid| st.users.iter().find(|u| &u.id == hid))
        .map(|u| u.name.clone())
        .unwrap_or_else(|| "Naməlum".to_string());

    let hist_loading = RwSignal::new(is_admin);
    let hist_rows = RwSignal::new(Vec::<HistoryDto>::new());
    let hist_err = RwSignal::new(Option::<String>::None);

    if is_admin {
        let c_load = item.code.clone();
        leptos::task::spawn_local(async move {
            let enc: String = js_sys::encode_uri_component(&c_load).into();
            let url = format!("/api/admin/item-history/{}", enc);
            match api_get::<ItemHistoryResponse>(&store, &url).await {
                Ok(resp) => hist_rows.set(resp.history),
                Err(e) => hist_err.set(Some(e)),
            }
            hist_loading.set(false);
        });
    }

    let cond_text = match item.condition.as_str() {
        "minor_defect" => "⚠️ Kiçik Qüsur",
        "broken" => "💔 Sınıq / Təmirdə",
        _ => "İdeal (Qüsursuz)",
    };

    let c_act = item.code.clone();
    let c_del = item.code.clone();
    let disp_del = format!("{} ({})", item.name, item.code);

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="display: flex; align-items: center; gap: 14px; margin-bottom: 16px;">
              <div class="gear-card-icon" style="width: 52px; height: 52px; font-size: 26px; display: flex; align-items: center; justify-content: center;">
                {render_category_icon(&item.category)}
              </div>
              <div style="flex: 1;">
                <div style="font-size: 17px; font-weight: 900; line-height: 1.2;">{format!("{} #{:02}", item.name, item.unit_number)}</div>
                <div style="display: flex; gap: 6px; margin-top: 4px; align-items: center; flex-wrap: wrap;">
                  <span style="font-family: monospace; font-weight: 800; color: var(--orange); font-size: 12px; background: rgba(255,107,0,0.15); padding: 2px 6px; border-radius: 6px;">{item.code.clone()}</span>
                  {if is_mine {
                      view! { <span class="tag-badge tag-avail">"📸 Məndədir"</span> }.into_any()
                  } else if is_avail {
                      view! { <span class="tag-badge tag-avail">"✅ Anbarda"</span> }.into_any()
                  } else {
                      view! { <span class="tag-badge tag-inuse">{format!("🔴 {} əlindədir", holder_name)}</span> }.into_any()
                  }}
                </div>
              </div>
            </div>

            <div style="background: var(--bg-surface); border: 1px solid var(--border-color); border-radius: 12px; padding: 12px; margin-bottom: 14px; font-size: 13px;">
              <div style="display: flex; justify-content: space-between; margin-bottom: 8px;">
                <span style="color: var(--text-muted);">"Kateqoriya:"</span>
                <span style="font-weight: 700;">{item.category}</span>
              </div>
              <div style="display: flex; justify-content: space-between; margin-bottom: 8px;">
                <span style="color: var(--text-muted);">"Vəziyyət:"</span>
                <span style="font-weight: 700;">{cond_text}</span>
              </div>
              <div style="display: flex; justify-content: space-between;">
                <span style="color: var(--text-muted);">"Cari Yer / Məsul:"</span>
                <span style="font-weight: 700;">{if is_avail { "Anbar (Baza)".to_string() } else { holder_name }}</span>
              </div>
            </div>

            <div style="display: flex; flex-direction: column; gap: 8px; margin-bottom: 12px;">
              {if is_mine {
                  view! { <button type="button" class="sheet-btn orange" on:click=move |_| store.active_sheet.set(ActiveSheet::ReturnItem(c_act.clone()))>"↩ Anbara Qaytar"</button> }.into_any()
              } else if is_avail {
                  view! { <button type="button" class="sheet-btn orange" on:click=move |_| { store.close_sheets(); grab_one_item(store, c_act.clone()); }>"✋ Bir Toxunuşla Götür"</button> }.into_any()
              } else {
                  view! { <button type="button" class="sheet-btn orange" on:click=move |_| store.active_sheet.set(ActiveSheet::Transfer(c_act.clone()))>"🤝 Təhvil Al"</button> }.into_any()
              }}
            </div>

            {if is_admin {
                view! {
                  <>
                    <div style="margin-bottom: 12px; padding-top: 10px; border-top: 1px dashed var(--border-color);">
                      <div style="font-size: 12px; font-weight: 900; color: var(--orange-light); margin-bottom: 8px; display:flex; align-items:center; justify-content:space-between;">
                        <span>"📜 Avadanlığın Tarixçəsi (Yalnız Admin)"</span>
                        <span style="font-size:11px; color:var(--text-muted);">{move || format!("{} qeyd", hist_rows.get().len())}</span>
                      </div>
                      <div style="max-height: 200px; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; padding-right: 4px;">
                        {move || {
                            if hist_loading.get() {
                                return view! { <div style="font-size:11px; color:var(--text-muted); padding:6px 0;">"⏳ Tarixçə yüklənir..."</div> }.into_any();
                            }
                            if let Some(err) = hist_err.get() {
                                return view! { <div style="font-size:11px; color:var(--red);">{format!("Xəta: {}", err)}</div> }.into_any();
                            }
                            let rows = hist_rows.get();
                            if rows.is_empty() {
                                return view! { <div style="font-size:11px; color:var(--text-muted); padding:6px 0;">"Bu avadanlıq üzrə hələlik əməliyyat qeydi yoxdur."</div> }.into_any();
                            }
                            rows.into_iter().map(|h| {
                                let d = tc_format_date_az(&h.timestamp);
                                let t = tc_format_time_az(&h.timestamp);
                                view! {
                                  <div style="background:var(--bg-base); border:1px solid var(--border-color); border-left:3px solid var(--orange); border-radius:0 10px 10px 0; padding:8px 10px; font-size:11px;">
                                    <div style="color:var(--text-muted); font-size:10px; font-weight:700; margin-bottom:2px;">{format!("🕒 {} · {}", d, t)}</div>
                                    <div>{render_history_action_label(&h)}</div>
                                  </div>
                                }
                            }).collect_view().into_any()
                        }}
                      </div>
                    </div>

                    <div style="padding-top: 10px; border-top: 1px dashed var(--border-color); display: flex; flex-direction: column; gap: 8px;">
                      <button type="button" class="sheet-btn" style="background: rgba(239, 68, 68, 0.15); border: 1px solid rgba(239, 68, 68, 0.4); color: #f87171;"
                        on:click=move |_| delete_gear_item_action(store, c_del.clone(), disp_del.clone(), true)>"🗑️ Bu Avadanlığı Bazadan Sil"</button>
                    </div>
                  </>
                }.into_any()
            } else {
                ().into_any()
            }}

            <button type="button" class="sheet-btn outline" style="margin-top: 8px;" on:click=move |_| store.close_sheets()>"Bağla"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn ManageGearSheet(store: AppStore) -> impl IntoView {
    let search = RwSignal::new(String::new());

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" style="max-height: 85vh; display: flex; flex-direction: column;" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px;">
              <div style="font-size: 17px; font-weight: 900; color: #f87171;">"🗑️ Avadanlıqları Sil və İdarə Et"</div>
              <span style="font-size: 12px; font-weight: 800; color: var(--text-muted);">{move || format!("Cəmi: {} ədəd", store.app_state.get().items.len())}</span>
            </div>
            <div style="margin-bottom: 10px;">
              <input type="text" class="search-input" placeholder="Avadanlıq adı və ya kod axtar..."
                prop:value=move || search.get() on:input=move |ev| search.set(event_target_value(&ev))/>
            </div>
            <div style="flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 8px; margin-bottom: 12px; max-height: 52vh; padding-right: 4px;">
              {move || {
                  let st = store.app_state.get();
                  let q = search.get();
                  let mut list: Vec<(u8, ItemDto)> = st.items.into_iter().filter_map(|i| {
                      let s = score_prefix_match(&i.name, &i.code, &q);
                      if s > 0 { Some((s, i)) } else { None }
                  }).collect();
                  if !q.trim().is_empty() {
                      list.sort_by(|a, b| b.0.cmp(&a.0));
                  }
                  if list.is_empty() {
                      return view! { <div style="text-align:center; padding:24px; color:var(--text-muted); font-size:13px;">"Avadanlıq tapılmadı"</div> }.into_any();
                  }
                  list.into_iter().map(|(_, it)| {
                      let is_avail = it.status == "available";
                      let holder = it.current_holder_id.as_ref().and_then(|hid| st.users.iter().find(|u| &u.id == hid)).map(|u| u.name.clone());
                      let st_text = if is_avail { "Anbarda".to_string() } else { holder.unwrap_or_else(|| "İstifadədə".to_string()) };
                      let cd = it.code.clone();
                      let disp = format!("{} ({})", it.name, it.code);
                      view! {
                        <div style="background:var(--bg-card); border:1px solid var(--border-color); border-radius:12px; padding:10px 12px; display:flex; align-items:center; gap:10px;">
                          <div style="font-size:22px; width:28px; text-align:center;">{render_category_icon(&it.category)}</div>
                          <div style="flex:1; min-width:0;">
                            <div style="font-size:13px; font-weight:800; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">{format!("{} #{:02}", it.name, it.unit_number)}</div>
                            <div style="font-size:11px; color:var(--text-muted); display:flex; gap:6px; align-items:center; margin-top:2px;">
                              <span style="font-family:monospace; color:var(--orange); font-weight:700;">{it.code.clone()}</span>
                              <span>"·"</span>
                              <span>{st_text}</span>
                            </div>
                          </div>
                          <button type="button" class="sheet-btn" style="width:auto; padding:6px 12px; font-size:11px; font-weight:800; background:rgba(239,68,68,0.15); border:1px solid rgba(239,68,68,0.4); color:#f87171;"
                            on:click=move |_| delete_gear_item_action(store, cd.clone(), disp.clone(), false)>"🗑️ Sil"</button>
                        </div>
                      }
                  }).collect_view().into_any()
              }}
            </div>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Bağla"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn ProfileSheet(store: AppStore) -> impl IntoView {
    let Some(me) = store.current_user.get_untracked() else {
        store.close_sheets();
        return ().into_any();
    };
    let is_admin = me.role == "ADMIN";
    let sel_avatar = RwSignal::new(if me.avatar.is_empty() { "👑".to_string() } else { me.avatar.clone() });
    let name_val = RwSignal::new(me.name.clone());
    let role_val = RwSignal::new(me.role.clone());
    let picker_open = RwSignal::new(false);
    let pw_box_open = RwSignal::new(false);
    let old_pw = RwSignal::new(String::new());
    let new_pw = RwSignal::new(String::new());

    let others: Vec<_> = store
        .app_state
        .get_untracked()
        .users
        .into_iter()
        .filter(|u| u.id != me.id)
        .collect();
    let other_admins_cnt = others.iter().filter(|u| u.role == "ADMIN").count();
    let candidates: Vec<_> = others.into_iter().filter(|u| u.role != "ADMIN").collect();
    let default_succ = if other_admins_cnt == 0 {
        candidates.first().map(|u| u.id.clone()).unwrap_or_default()
    } else {
        String::new()
    };
    let successor_id = RwSignal::new(default_succ);

    let on_avatar_file = move |ev: web_sys::Event| {
        let Some(file) = file_from_input_ev(&ev) else {
            return;
        };
        store.show_toast("Şəkil hazırlanır və yüklənir...", "success");
        leptos::task::spawn_local(async move {
            let compressed = compress_image_file(&file, 512).await;
            let Ok(fd) = FormData::new() else {
                return;
            };
            let _ = fd.append_with_blob_and_filename("file", &compressed, "avatar.jpg");
            match api_post_form::<UploadPhotoResponse>(&store, "/api/upload-photo", &fd).await {
                Ok(up) => {
                    sel_avatar.set(up.url);
                    store.show_toast("Şəkil uğurla seçildi! İndi Yadda Saxla basın", "success");
                }
                Err(e) => store.show_toast(format!("Şəkil yüklənmədi: {}", e), "error"),
            }
        });
    };

    let change_pw = move |_| {
        let npw = new_pw.get_untracked().trim().to_string();
        if npw.chars().count() < 4 {
            store.show_toast("Yeni şifrə ən azı 4 simvol olmalıdır!", "warn");
            return;
        }
        let opw = old_pw.get_untracked().trim().to_string();
        leptos::task::spawn_local(async move {
            let req = ChangePasswordReq {
                current_password: opw,
                new_password: npw,
            };
            match api_post_json::<ChangePasswordReq, ApiOk>(&store, "/api/auth/change-password", &req).await {
                Ok(resp) => {
                    store.current_user.update(|cu| {
                        if let Some(u) = cu {
                            u.has_password = true;
                            if let Ok(js) = serde_json::to_string(u) {
                                ls_set("tc_user", &js);
                            }
                        }
                    });
                    pw_box_open.set(false);
                    old_pw.set(String::new());
                    new_pw.set(String::new());
                    store.show_toast(resp.message, "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    let save_profile = move |_| {
        let n = name_val.get_untracked().trim().to_string();
        let r = role_val.get_untracked();
        if n.is_empty() {
            store.show_toast("Ad və soyad boş ola bilməz!", "error");
            return;
        }
        if r == "ADMIN" && !is_admin {
            store.show_toast("ADMIN rolunu yalnız mövcud Admin təyin edə bilər!", "error");
            return;
        }
        let av = sel_avatar.get_untracked();
        let mut payload = vec![UserUpdateEntry {
            id: me.id.clone(),
            name: n.clone(),
            role: Some(r.clone()),
            phone: None,
            avatar: Some(av.clone()),
        }];
        if is_admin && r != "ADMIN" {
            let succ_id = successor_id.get_untracked();
            if other_admins_cnt == 0 && succ_id.is_empty() {
                store.show_toast("Adminlikdən çıxmaq üçün yerinizə yeni Admin seçməlisiniz!", "warn");
                return;
            }
            if !succ_id.is_empty() {
                if let Some(succ) = store.app_state.get_untracked().users.into_iter().find(|u| u.id == succ_id) {
                    payload.push(UserUpdateEntry {
                        id: succ.id,
                        name: succ.name,
                        role: Some("ADMIN".to_string()),
                        phone: None,
                        avatar: Some(succ.avatar),
                    });
                }
            }
        }
        leptos::task::spawn_local(async move {
            let req = UpdateUsersReq { users: payload };
            match api_post_json::<UpdateUsersReq, ApiOk>(&store, "/api/users/update", &req).await {
                Ok(_) => {
                    store.current_user.update(|cu| {
                        if let Some(u) = cu {
                            u.name = n;
                            u.role = r;
                            u.avatar = av;
                            if let Ok(js) = serde_json::to_string(u) {
                                ls_set("tc_user", &js);
                            }
                        }
                    });
                    store.close_sheets();
                    store.show_toast("Profil məlumatlarınız yeniləndi! 🎉", "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(format!("Yadda saxlamaq olmadı: {}", e), "error"),
            }
        });
    };

    let logout = move |_| {
        let tok = get_auth_token(&store);
        if !tok.is_empty() {
            leptos::task::spawn_local(async move {
                let _ = api_post_empty::<ApiOk>(&store, "/api/auth/logout").await;
            });
        }
        force_relogin(&store, None);
    };

    let roles = role_options(is_admin);
    let has_pw = me.has_password;

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="text-align: center; margin-bottom: 14px;">
              <div class="profile-avatar-large" on:click=move |_| picker_open.update(|v| *v = !*v) title="Loqonu dəyişmək üçün toxunun">
                {move || render_user_avatar(&sel_avatar.get(), 64)}
              </div>
              <div style="font-size: 11px; color: var(--orange); font-weight: 700; cursor: pointer; margin-top: 4px;" on:click=move |_| picker_open.update(|v| *v = !*v)>
                "🔄 Loqonu / Şəkli Dəyiş"
              </div>
            </div>

            {move || if picker_open.get() {
                view! {
                  <div style="background: var(--bg-surface); border: 1px solid var(--border-color); border-radius: 14px; padding: 12px; margin-bottom: 14px;">
                    <div style="font-size: 11px; font-weight: 800; color: var(--text-muted); margin-bottom: 8px; text-transform: uppercase;">
                      "Hazır loqolar və emojilər:"
                    </div>
                    <div class="avatar-emoji-grid">
                      {AVATAR_PRESETS.into_iter().map(|em| {
                          let active = move || sel_avatar.get() == em;
                          view! {
                            <div class=move || if active() { "avatar-emoji-item selected" } else { "avatar-emoji-item" } on:click=move |_| {
                                sel_avatar.set(em.to_string());
                                store.show_toast(format!("Loqo seçildi: {}", em), "success");
                            }>{em}</div>
                          }
                      }).collect_view()}
                    </div>
                    <div style="margin-top: 10px; padding-top: 10px; border-top: 1px dashed var(--border-color); display: flex; flex-direction: column; gap: 8px;">
                      <span style="font-size: 11px; font-weight: 700; color: var(--text-secondary);">"Və ya şəxsi şəkil yüklə:"</span>
                      <div style="display:flex; gap:8px;">
                        <label class="btn-upload-avatar" style="flex:1; text-align:center;">
                          "📷 Şəkil Çək"
                          <input type="file" accept="image/*" capture="user" style="display:none;" on:change=on_avatar_file/>
                        </label>
                        <label class="btn-upload-avatar" style="flex:1; text-align:center;">
                          "🖼️ Qalereya"
                          <input type="file" accept="image/*" style="display:none;" on:change=on_avatar_file/>
                        </label>
                      </div>
                    </div>
                  </div>
                }.into_any()
            } else {
                ().into_any()
            }}

            <div style="display: flex; flex-direction: column; gap: 10px; margin-bottom: 14px;">
              <div>
                <label style="font-size: 11px; font-weight: 800; color: var(--text-muted); text-transform: uppercase;">"Ad və Soyad:"</label>
                <input type="text" class="search-input" style="width: 100%; margin-top: 4px; padding: 10px 12px; font-weight: 700;"
                  prop:value=move || name_val.get() on:input=move |ev| name_val.set(event_target_value(&ev))/>
              </div>
              <div>
                <label style="font-size: 11px; font-weight: 800; color: var(--text-muted); text-transform: uppercase;">"İşçi Rolu (Vəzifə):"</label>
                <select class="role-select-box" style="width: 100%; margin-top: 4px; padding: 10px 12px; background: var(--bg-surface); border: 1px solid var(--border-color); border-radius: 10px; color: var(--text-primary); font-size: 13px; font-weight: 700; outline: none;"
                  on:change=move |ev| role_val.set(event_target_value(&ev))>
                  {roles.into_iter().map(|(val, lbl)| {
                      let sel = role_val.get_untracked() == val;
                      view! { <option value=val selected=sel>{lbl}</option> }
                  }).collect_view()}
                </select>
              </div>

              {move || {
                  if is_admin && role_val.get() != "ADMIN" {
                      let lbl = if other_admins_cnt > 0 {
                          "👑 İstəsəniz yerinizə əlavə yeni Admin seçə bilərsiniz:"
                      } else {
                          "👑 Adminlikdən çıxırsınız — yerinizə yeni Admin seçin:"
                      };
                      let cands = candidates.clone();
                      view! {
                        <div style="background: var(--orange-bg); border: 1px solid rgba(232, 89, 12, 0.35); border-radius: 12px; padding: 10px 12px;">
                          <label style="display:block; font-size: 11px; font-weight: 800; color: var(--orange); margin-bottom: 6px;">{lbl}</label>
                          <select style="width: 100%; padding: 9px 10px; background: var(--bg-surface); border: 1px solid var(--border-color); border-radius: 9px; color: var(--text-primary); font-size: 13px; font-weight: 700; outline: none;"
                            on:change=move |ev| successor_id.set(event_target_value(&ev))>
                            {if other_admins_cnt > 0 {
                                view! { <option value="">"— Ehtiyac yoxdur (başqa Admin var) —"</option> }.into_any()
                            } else { ().into_any() }}
                            {cands.into_iter().map(|u| {
                                let role_s = if u.role.is_empty() { "OPERATOR" } else { &u.role };
                                view! { <option value=u.id>{format!("{} ({})", u.name, role_s)}</option> }
                            }).collect_view()}
                          </select>
                        </div>
                      }.into_any()
                  } else {
                      ().into_any()
                  }
              }}
            </div>

            {move || if pw_box_open.get() {
                view! {
                  <div style="background: var(--bg-surface); border: 1px solid var(--border-color); border-radius: 12px; padding: 12px; margin-bottom: 12px;">
                    <div style="font-size: 12px; font-weight: 800; color: var(--orange); margin-bottom: 8px;">"🔒 Şifrəni Yenilə / Təyin Et"</div>
                    {if has_pw {
                        view! { <input type="password" class="search-input" placeholder="Hazırkı şifrəniz" style="margin-bottom: 8px; padding: 9px 12px;" prop:value=move || old_pw.get() on:input=move |ev| old_pw.set(event_target_value(&ev))/> }.into_any()
                    } else { ().into_any() }}
                    <input type="password" class="search-input" placeholder="Yeni şifrə (ən azı 4 simvol)" style="margin-bottom: 8px; padding: 9px 12px;"
                      prop:value=move || new_pw.get() on:input=move |ev| new_pw.set(event_target_value(&ev))/>
                    <button type="button" class="sheet-btn orange" style="padding: 9px; font-size: 13px;" on:click=change_pw>"💾 Yeni Şifrəni Yadda Saxla"</button>
                  </div>
                }.into_any()
            } else {
                ().into_any()
            }}

            <div style="display:flex; flex-direction:column; gap:8px;">
              <button type="button" class="sheet-btn orange" on:click=save_profile>"💾 Məlumatları Yadda Saxla"</button>
              <button type="button" class="sheet-btn outline" on:click=move |_| pw_box_open.update(|v| *v = !*v)>"🔒 Şifrəni Dəyiş / Təyin Et"</button>
              <button type="button" class="sheet-btn outline" on:click=logout>"👤 Hesabdan Çıx / İstifadəçi Dəyiş"</button>
              {if is_admin {
                  view! { <button type="button" class="sheet-btn outline" on:click=move |_| store.active_sheet.set(ActiveSheet::EditUsers)>"⚙️ Bütün İşçiləri İdarə Et (Admin)"</button> }.into_any()
              } else { ().into_any() }}
              <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Bağla"</button>
            </div>
          </div>
        </div>
    }.into_any()
}

#[component]
fn EditUsersSheet(store: AppStore) -> impl IntoView {
    let my_id = store.current_user.get_untracked().map(|u| u.id).unwrap_or_default();
    let users_draft = RwSignal::new(store.app_state.get_untracked().users);
    let roles = role_options(true);

    let reset_pw = move |uid: String, uname: String| {
        if !tc_confirm(&format!("{} üçün şifrəni sıfırlamaq istəyirsiniz?\nNövbəti girişdə özü yeni şifrə təyin edəcək.", uname)) {
            return;
        }
        leptos::task::spawn_local(async move {
            let req = AdminResetPasswordReq { target_user_id: uid.clone() };
            match api_post_json::<AdminResetPasswordReq, ApiOk>(&store, "/api/auth/admin-reset-password", &req).await {
                Ok(resp) => {
                    store.show_toast(resp.message, "success");
                    users_draft.update(|list| {
                        if let Some(u) = list.iter_mut().find(|x| x.id == uid) {
                            u.has_password = false;
                        }
                    });
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    let save_all = move |_| {
        let draft = users_draft.get_untracked();
        if !draft.iter().any(|u| u.role == "ADMIN") {
            store.show_toast("Sistemdə ən azı 1 nəfər ADMIN qalmalıdır!", "warn");
            return;
        }
        let entries: Vec<UserUpdateEntry> = draft
            .into_iter()
            .map(|u| UserUpdateEntry {
                id: u.id,
                name: u.name,
                role: Some(u.role),
                phone: Some(u.phone),
                avatar: Some(u.avatar),
            })
            .collect();
        leptos::task::spawn_local(async move {
            let req = UpdateUsersReq { users: entries };
            match api_post_json::<UpdateUsersReq, ApiOk>(&store, "/api/users/update", &req).await {
                Ok(_) => {
                    store.close_sheets();
                    store.show_toast("İstifadəçi məlumatları yeniləndi", "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 12px;">"👥 Əməkdaşların Adları və Rolları"</div>
            <div style="display:flex; flex-direction:column; gap:8px; max-height:55vh; overflow-y:auto; margin-bottom:12px;">
              {move || users_draft.get().into_iter().enumerate().map(|(idx, u)| {
                  let lock_icon = if u.has_password { "🔒" } else { "🆕" };
                  let show_reset = u.id != my_id && u.has_password;
                  let uid_rst = u.id.clone();
                  let unm_rst = u.name.clone();
                  let role_cur = u.role.clone();
                  let r_opts = roles.clone();
                  view! {
                    <div style="background:var(--bg-card); border-radius:12px; padding:10px; display:flex; gap:6px; align-items:center;">
                      <span style="font-size:20px; width:28px; text-align:center;">{render_user_avatar(&u.avatar, 24)}</span>
                      <span style="font-size:12px;">{lock_icon}</span>
                      <input type="text" class="search-input" style="flex:1; min-width:80px; padding:8px 8px; font-size:13px;"
                        prop:value=u.name
                        on:input=move |ev| {
                            let val = event_target_value(&ev);
                            users_draft.update(|l| if let Some(x) = l.get_mut(idx) { x.name = val; });
                        }/>
                      <select style="padding:8px 6px; background:var(--bg-surface); border:1px solid var(--border-color); border-radius:8px; color:var(--text-primary); font-size:11px; outline:none;"
                        on:change=move |ev| {
                            let val = event_target_value(&ev);
                            users_draft.update(|l| if let Some(x) = l.get_mut(idx) { x.role = val; });
                        }>
                        {r_opts.into_iter().map(|(rv, rl)| {
                            view! { <option value=rv selected=role_cur == rv>{rl}</option> }
                        }).collect_view()}
                      </select>
                      {if show_reset {
                          view! {
                            <button type="button" title="Şifrəni sıfırla" style="padding:6px 8px; background:rgba(255,107,0,0.15); border:1px solid rgba(255,107,0,0.4); color:var(--orange); border-radius:8px; font-size:11px; font-weight:800; cursor:pointer;"
                              on:click=move |_| reset_pw(uid_rst.clone(), unm_rst.clone())>"🔑"</button>
                          }.into_any()
                      } else { ().into_any() }}
                    </div>
                  }
              }).collect_view()}
            </div>
            <button type="button" class="sheet-btn orange" on:click=save_all>"Yadda Saxla"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn ChatGearPickerSheet(store: AppStore) -> impl IntoView {
    let search = RwSignal::new(String::new());

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 10px;">"📦 Çata Avadanlıq Əlavə Et"</div>
            <div class="search-wrapper">
              <span class="search-icon-pos">"🔍"</span>
              <input type="text" class="search-input" placeholder="Avadanlıq adı və ya kodu axtar..."
                prop:value=move || search.get() on:input=move |ev| search.set(event_target_value(&ev))/>
            </div>
            <div style="max-height: 45vh; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; margin-bottom: 12px;">
              {move || {
                  let st = store.app_state.get();
                  let q = search.get();
                  let mut list: Vec<(u8, ItemDto)> = st.items.into_iter().filter_map(|i| {
                      let s = score_prefix_match(&i.name, &i.code, &q);
                      if s > 0 { Some((s, i)) } else { None }
                  }).collect();
                  if !q.trim().is_empty() {
                      list.sort_by(|a, b| b.0.cmp(&a.0));
                  }
                  list.into_iter().take(40).map(|(_, it)| {
                      let holder = it.current_holder_id.as_ref().and_then(|hid| st.users.iter().find(|u| &u.id == hid)).map(|u| u.name.clone());
                      let st_lbl = if it.status == "available" { "S1 Anbar".to_string() } else { holder.unwrap_or_else(|| "İstifadədə".to_string()) };
                      let code_att = it.code.clone();
                      let name_att = format!("{} #{:02}", it.name, it.unit_number);
                      view! {
                        <div class="bulk-ret-row" on:click=move |_| {
                            store.pending_chat_gear.set(Some(PendingChatGear {
                                code: code_att.clone(),
                                name: name_att.clone(),
                            }));
                            store.close_sheets();
                        }>
                          <span style="font-size:20px;">{render_category_icon(&it.category)}</span>
                          <div style="flex:1; min-width:0;">
                            <div style="font-size:13px; font-weight:800;">{format!("{} #{:02}", it.name, it.unit_number)}</div>
                            <div style="font-size:11px; color:var(--text-muted);">{format!("{} · {}", it.code, st_lbl)}</div>
                          </div>
                          <span style="color:var(--orange); font-weight:800; font-size:12px;">"Seç"</span>
                        </div>
                      }
                  }).collect_view()
              }}
            </div>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Bağla"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn MobileMoreSheet(store: AppStore) -> impl IntoView {
    let is_admin = store.current_user.get_untracked().map(|u| u.role == "ADMIN").unwrap_or(false);
    let dmg_cnt = store.app_state.get_untracked().damages.iter().filter(|d| !d.resolved).count();

    let toggle_theme = move |_| {
        let next = if store.theme.get_untracked() == "light" { "dark" } else { "light" };
        tc_apply_theme(next);
        store.theme.set(next.to_string());
        vibrate_short();
    };

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size: 17px; font-weight: 900; margin-bottom: 12px;">"☰ Bölmələr və Ayarlar"</div>
            <div style="display:flex; flex-direction:column; gap:8px;">
              <button type="button" class="sheet-btn outline" on:click=move |_| { store.close_sheets(); store.switch_tab(ActiveTab::Studios); }>"🏢 Studiyalar və Məkanlar"</button>
              <button type="button" class="sheet-btn outline" on:click=move |_| { store.close_sheets(); store.switch_tab(ActiveTab::Damages); }>
                "⚠️ Zədələr və Təmir "
                {if dmg_cnt > 0 { view! { <span class="tag-badge tag-dmg" style="margin-left:6px;">{dmg_cnt}</span> }.into_any() } else { ().into_any() }}
              </button>
              {if is_admin {
                  view! { <button type="button" class="sheet-btn orange" on:click=move |_| { store.close_sheets(); store.switch_tab(ActiveTab::Admin); }>"⚙️ Admin İdarəetmə Paneli"</button> }.into_any()
              } else { ().into_any() }}
              <button type="button" class="sheet-btn outline" on:click=move |_| { store.close_sheets(); store.active_sheet.set(ActiveSheet::Profile); }>"👤 Profilim, Avatar və Şifrə"</button>
              <button type="button" class="sheet-btn outline" on:click=toggle_theme>"🌓 Temanı Dəyiş (Açıq / Tünd)"</button>
              <a href="/download" class=move || if store.is_standalone.get() { "sheet-btn outline hidden" } else { "sheet-btn outline" } style="text-decoration:none;">
                "📲 Telefonuma Tətbiq Kimi Quraşdır / APK"
              </a>
              <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Bağla"</button>
            </div>
          </div>
        </div>
    }.into_any()
}

#[component]
fn ConfirmCheckoutSheet(store: AppStore, code: String) -> impl IntoView {
    let item = store
        .app_state
        .get_untracked()
        .items
        .into_iter()
        .find(|i| i.code == code);
    let Some(item) = item else {
        store.close_sheets();
        return ().into_any();
    };
    let item_code = item.code.clone();
    let confirm = move |_| {
        let Some(u) = store.current_user.get_untracked() else {
            return;
        };
        let c = item_code.clone();
        store.close_sheets();
        vibrate_action();
        leptos::task::spawn_local(async move {
            let req = CheckoutReq {
                item_code: c,
                user_id: u.id,
                note: String::new(),
            };
            match api_post_json::<CheckoutReq, ApiOk>(&store, "/api/action/checkout", &req).await {
                Ok(resp) => {
                    tc_trigger_confetti();
                    store.show_toast(format!("🔥 {}", resp.message), "success");
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="display:flex; align-items:center; gap:12px; margin-bottom:14px;">
              <div class="gr-icon" style="width:48px; height:48px; flex-shrink:0;">{render_category_icon(&item.category)}</div>
              <div style="min-width:0; flex:1;">
                <div style="font-size:16px; font-weight:900; color:var(--text-primary); line-height:1.25;">{format!("{} #{:02}", item.name, item.unit_number)}</div>
                <div style="display:flex; align-items:center; gap:6px; margin-top:5px;">
                  <span class="gr-code-pill">{item.code.clone()}</span>
                  <span class="tag-badge tag-avail"><span class="status-dot green"></span>"Hazır"</span>
                </div>
              </div>
            </div>
            <div style="font-size:13.5px; color:var(--text-secondary); font-weight:600; margin-bottom:16px; line-height:1.45;">
              "Bu avadanlığı adınıza götürmək istəyirsiniz?"
            </div>
            <button type="button" class="sheet-btn orange" on:click=confirm>"✋ Bəli, Götür"</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}

#[component]
fn ConfirmBulkCheckoutSheet(store: AppStore, codes: Vec<String>) -> impl IntoView {
    let cnt = codes.len();
    let confirm = move |_| {
        let list = codes.clone();
        store.close_sheets();
        vibrate_action();
        leptos::task::spawn_local(async move {
            let req = BulkCheckoutReq {
                item_codes: list,
                note: String::new(),
            };
            match api_post_json::<BulkCheckoutReq, ApiOk>(&store, "/api/action/bulk-checkout", &req).await {
                Ok(resp) => {
                    tc_trigger_confetti();
                    store.show_toast(resp.message, "success");
                    store.selected_bulk_codes.update(|s| s.clear());
                    store.bulk_select_mode.set(false);
                    let _ = fetch_app_state(&store).await;
                }
                Err(e) => store.show_toast(e, "error"),
            }
        });
    };

    view! {
        <div class="sheet-overlay active" on:click=move |_| store.close_sheets()>
          <div class="sheet-panel" on:click=move |ev| ev.stop_propagation()>
            <div class="sheet-drag-handle"></div>
            <div style="font-size:17px; font-weight:900; margin-bottom:8px;">"📦 Toplu Götürmə Təsdiqi"</div>
            <div style="font-size:13.5px; color:var(--text-secondary); font-weight:600; margin-bottom:16px; line-height:1.45;">
              {format!("Seçilmiş {} avadanlığı bir dəfəlik adınıza götürmək istəyirsiniz?", cnt)}
            </div>
            <button type="button" class="sheet-btn orange" on:click=confirm>{format!("✋ Bəli, Hamısını Götür ({})", cnt)}</button>
            <button type="button" class="sheet-btn outline" on:click=move |_| store.close_sheets()>"Ləğv et"</button>
          </div>
        </div>
    }.into_any()
}
