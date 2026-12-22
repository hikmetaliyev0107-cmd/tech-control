use std::collections::HashMap;

use leptos::prelude::*;
use tech_control_shared::{ApiOk, CheckoutReq, ItemDto};

use crate::api::{api_post_json, fetch_app_state};
use crate::bridge::{first_word, score_prefix_match, tc_confirm, tc_trigger_confetti, vibrate_action, vibrate_short};
use crate::icons::{render_category_icon, CATEGORIES};
use crate::state::{ActiveSheet, AppStore};

pub fn grab_one_item(store: AppStore, code: String) {
    let Some(u) = store.current_user.get_untracked() else {
        return;
    };
    if u.role == "VIEWER" {
        store.show_toast("Viewer rejimindəsiniz — avadanlıq götürmək icazəniz yoxdur", "warn");
        return;
    }
    let item_label = store
        .app_state
        .get_untracked()
        .items
        .into_iter()
        .find(|i| i.code == code)
        .map(|i| format!("{} #{:02} ({})", i.name, i.unit_number, i.code))
        .unwrap_or_else(|| code.clone());
    if !tc_confirm(&format!("Bu avadanlığı götürmək istəyirsiniz?\n\n{}", item_label)) {
        return;
    }
    vibrate_action();
    leptos::task::spawn_local(async move {
        let req = CheckoutReq {
            item_code: code,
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
}

#[derive(Clone, PartialEq)]
struct ModelGroup {
    key: String,
    name: String,
    category: String,
    units: Vec<ItemDto>,
}

#[component]
pub fn CatalogTab(store: AppStore) -> impl IntoView {
    let grouped_models = Memo::new(move |_| {
        let st = store.app_state.get();
        let cat = store.catalog_cat.get();
        let q = store.catalog_search.get();
        let q_trimmed = q.trim();

        let mut scored: Vec<(u8, ItemDto)> = st
            .items
            .into_iter()
            .filter(|i| cat == "all" || i.category == cat)
            .filter_map(|i| {
                let s = score_prefix_match(&i.name, &i.code, q_trimmed);
                if s > 0 { Some((s, i)) } else { None }
            })
            .collect();

        if !q_trimmed.is_empty() {
            scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        }

        let mut order: Vec<String> = Vec::new();
        let mut map: HashMap<String, ModelGroup> = HashMap::new();
        for (_, it) in scored {
            let gk = format!("{}::{}", it.category, it.name);
            if !map.contains_key(&gk) {
                order.push(gk.clone());
                map.insert(
                    gk.clone(),
                    ModelGroup {
                        key: gk.clone(),
                        name: it.name.clone(),
                        category: it.category.clone(),
                        units: Vec::new(),
                    },
                );
            }
            if let Some(g) = map.get_mut(&gk) {
                g.units.push(it);
            }
        }
        order
            .into_iter()
            .filter_map(|k| map.remove(&k))
            .collect::<Vec<_>>()
    });

    let toggle_bulk = move |_| {
        if store
            .current_user
            .get_untracked()
            .map(|u| u.role == "VIEWER")
            .unwrap_or(false)
        {
            store.show_toast("Viewer rejimində avadanlıq seçmək olmaz", "warn");
            return;
        }
        let next = !store.bulk_select_mode.get_untracked();
        store.bulk_select_mode.set(next);
        if !next {
            store.selected_bulk_codes.update(|s| s.clear());
        }
    };

    let select_all_avail = move |_| {
        let cat = store.catalog_cat.get_untracked();
        let q = store.catalog_search.get_untracked();
        let st = store.app_state.get_untracked();
        store.selected_bulk_codes.update(|sel| {
            for item in &st.items {
                if item.status != "available" {
                    continue;
                }
                if cat != "all" && item.category != cat {
                    continue;
                }
                if !q.trim().is_empty() && score_prefix_match(&item.name, &item.code, &q) == 0 {
                    continue;
                }
                sel.insert(item.code.clone());
            }
        });
    };

    let clear_bulk = move |_| {
        store.selected_bulk_codes.update(|s| s.clear());
        store.bulk_select_mode.set(false);
    };

    let toggle_code = move |code: String| {
        store.selected_bulk_codes.update(|sel| {
            if !sel.remove(&code) {
                sel.insert(code);
            }
        });
        vibrate_short();
    };

    view! {
        <section id="tab-catalog" class="tab-pane active">
          <div style="display:flex; gap:8px; align-items:center; margin-bottom:10px;">
            <div class="search-wrapper" style="flex:1; margin-bottom:0;">
              <span class="search-icon-pos" aria-hidden="true"><svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg></span>
              <input
                type="text"
                id="catalog-search-input"
                class="search-input"
                placeholder="Avadanlıq axtar (FX3, Godox, 70-200)..."
                prop:value=move || store.catalog_search.get()
                on:input=move |ev| store.catalog_search.set(event_target_value(&ev))
              />
            </div>
            <button
              type="button"
              id="btn-bulk-select-toggle"
              class=move || if store.bulk_select_mode.get() { "btn-bulk-toggle active" } else { "btn-bulk-toggle" }
              on:click=toggle_bulk
            >
              <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="9 11 12 14 22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg>
              <span>"Çoxlu Seç"</span>
            </button>
          </div>

          <div id="bulk-toolbar-row" class=move || if store.bulk_select_mode.get() { "" } else { "hidden" } style="display:flex; justify-content:space-between; align-items:center; background:var(--orange-bg); border:1px solid rgba(249,115,22,0.3); border-radius:12px; padding:8px 12px; margin-bottom:10px; font-size:12px;">
            <span style="font-weight:800; color:var(--orange-light);">"☑️ Götürmək üçün hazır avadanlıqlara toxunun"</span>
            <div style="display:flex; gap:6px;">
              <button type="button" class="btn-upload-avatar" style="padding:5px 9px; font-size:11px;" on:click=select_all_avail>"Hamısını Seç"</button>
              <button type="button" class="btn-upload-avatar" style="padding:5px 9px; font-size:11px;" on:click=clear_bulk>"Ləğv Et"</button>
            </div>
          </div>

          <div class="chip-scroll" id="catalog-chips-container">
            {move || {
                let items = store.app_state.get().items;
                let total_len = items.len();
                let cur_cat = store.catalog_cat.get();
                let mut chips = Vec::with_capacity(CATEGORIES.len() + 1);
                chips.push(view! {
                    <div class=if cur_cat == "all" { "filter-chip active" } else { "filter-chip" } on:click=move |_| {
                        store.catalog_cat.set("all".to_string());
                        vibrate_short();
                    }>
                      {format!("Hamısı ({})", total_len)}
                    </div>
                }.into_any());
                for cat in CATEGORIES {
                    let count = items.iter().filter(|i| i.category == cat).count();
                    let active = cur_cat == cat;
                    chips.push(view! {
                        <div class=if active { "filter-chip active" } else { "filter-chip" } on:click=move |_| {
                            store.catalog_cat.set(cat.to_string());
                            vibrate_short();
                        }>
                          {render_category_icon(cat)}
                          <span>{format!(" {} ({})", cat, count)}</span>
                        </div>
                    }.into_any());
                }
                chips.collect_view()
            }}
          </div>

          <div class="gear-grid" id="catalog-gear-container">
            {move || {
                let groups = grouped_models.get();
                if groups.is_empty() {
                    return view! { <div style="text-align:center; padding:30px; color:var(--text-muted); font-size:13px;">"Uyğun avadanlıq tapılmadı"</div> }.into_any();
                }

                let users = store.app_state.get().users;
                let my_id = store.current_user.get().map(|u| u.id);
                let bulk = store.bulk_select_mode.get();
                let sel_codes = store.selected_bulk_codes.get();
                let exp_groups = store.expanded_groups.get();

                groups.into_iter().map(|grp| {
                    if grp.units.len() == 1 {
                        let item = grp.units[0].clone();
                        let is_avail = item.status == "available";
                        let is_mine = my_id.as_deref() == item.current_holder_id.as_deref() && my_id.is_some();
                        let holder_name = item.current_holder_id.as_ref()
                            .and_then(|hid| users.iter().find(|u| &u.id == hid))
                            .map(|u| u.name.clone())
                            .unwrap_or_else(|| "Naməlum".to_string());
                        let is_checked = bulk && is_avail && sel_codes.contains(&item.code);

                        let status_cls = if item.condition == "broken" {
                            "is-broken"
                        } else if is_mine {
                            "is-mine"
                        } else if is_avail {
                            "is-avail"
                        } else {
                            "is-inuse"
                        };
                        let tile_cls = format!(
                            "gear-row gear-tile gear-group-card {} {}",
                            status_cls,
                            if is_checked { "bulk-selected" } else { "" }
                        );

                        let code_tile = item.code.clone();
                        let code_btn = item.code.clone();
                        let code_chk = item.code.clone();

                        return view! {
                          <div class=tile_cls on:click=move |_| {
                              if bulk && is_avail {
                                  toggle_code(code_tile.clone());
                              } else {
                                  store.active_sheet.set(ActiveSheet::GearDetail(code_tile.clone()));
                              }
                          }>
                            <div style="display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap; width:100%;">
                              <div style="display:flex; align-items:center; gap:10px; min-width:0; flex:1;">
                                <div class="gr-icon">{render_category_icon(&item.category)}</div>
                                <div style="min-width:0;">
                                  <div class="gr-title" title=item.name.clone()>{format!("{} #{:02}", item.name, item.unit_number)}</div>
                                  <div class="gr-meta" style="margin-top:3px;">
                                    {if bulk && is_avail {
                                        view! { <span class=if is_checked { "tag-badge tag-avail" } else { "tag-badge" } style="font-size:11px;">{if is_checked { "Seçildi" } else { "Seç" }}</span> }.into_any()
                                    } else if is_mine {
                                        view! { <span class="tag-badge tag-avail"><span class="status-dot teal"></span>"Məndə"</span> }.into_any()
                                    } else if is_avail {
                                        view! { <span class="tag-badge tag-avail"><span class="status-dot green"></span>"Hazır"</span> }.into_any()
                                    } else {
                                        view! { <span class="tag-badge tag-inuse"><span class="status-dot amber"></span>{first_word(&holder_name)}</span> }.into_any()
                                    }}
                                    <span class="gr-code-pill">{item.code.clone()}</span>
                                    {if item.is_stationary { view! { <span class="tag-badge tag-stat">"Daimi"</span> }.into_any() } else { ().into_any() }}
                                    {if item.condition == "broken" {
                                        view! { <span class="tag-badge tag-dmg">"Sınıq"</span> }.into_any()
                                    } else if item.condition == "minor_defect" {
                                        view! { <span class="tag-badge tag-dmg">"Qüsur"</span> }.into_any()
                                    } else { ().into_any() }}
                                  </div>
                                </div>
                              </div>
                              <div class="gear-group-header-actions">
                                {if bulk && is_avail {
                                    let btn_st = if is_checked {
                                        "padding:7px 13px; font-size:11.5px; background:var(--green);"
                                    } else {
                                        "padding:7px 13px; font-size:11.5px; background:var(--bg-slot); color:var(--text-primary); box-shadow:none;"
                                    };
                                    view! {
                                      <button type="button" class="btn-grab-touch" style=btn_st on:click=move |ev| {
                                          ev.stop_propagation();
                                          toggle_code(code_chk.clone());
                                      }>{if is_checked { "Seçildi" } else { "+ Seç" }}</button>
                                    }.into_any()
                                } else if is_mine {
                                    view! {
                                      <button type="button" class="mg-return-btn" style="padding:7px 13px; font-size:11.5px;" on:click=move |ev| {
                                          ev.stop_propagation();
                                          store.active_sheet.set(ActiveSheet::ReturnItem(code_btn.clone()));
                                      }>"Qaytar"</button>
                                    }.into_any()
                                } else if is_avail {
                                    view! {
                                      <button type="button" class="btn-grab-touch" style="padding:7px 14px; font-size:11.5px;" on:click=move |ev| {
                                          ev.stop_propagation();
                                          grab_one_item(store, code_btn.clone());
                                      }>"Götür"</button>
                                    }.into_any()
                                } else {
                                    view! {
                                      <button type="button" class="btn-transfer-touch" style="padding:7px 13px; font-size:11.5px;" on:click=move |ev| {
                                          ev.stop_propagation();
                                          store.active_sheet.set(ActiveSheet::Transfer(code_btn.clone()));
                                      }>"Təhvil al"</button>
                                    }.into_any()
                                }}
                              </div>
                            </div>
                          </div>
                        }.into_any();
                    }

                    // Multi-unit model card
                    let avail_units: Vec<&ItemDto> = grp.units.iter().filter(|u| u.status == "available").collect();
                    let mine_units: Vec<&ItemDto> = grp.units.iter().filter(|u| my_id.is_some() && u.current_holder_id.as_deref() == my_id.as_deref()).collect();
                    let in_use_units: Vec<&ItemDto> = grp.units.iter().filter(|u| u.status != "available" && u.current_holder_id.as_deref() != my_id.as_deref()).collect();
                    let is_expanded = exp_groups.contains(&grp.key);
                    let avail_codes: Vec<String> = avail_units.iter().map(|u| u.code.clone()).collect();
                    let all_grp_checked = bulk && !avail_codes.is_empty() && avail_codes.iter().all(|c| sel_codes.contains(c));

                    let first_avail_code = avail_units.first().map(|u| u.code.clone());
                    let first_mine_code = mine_units.first().map(|u| u.code.clone());
                    let first_inuse_code = in_use_units.first().map(|u| u.code.clone());

                    let card_cls = format!(
                        "gear-row gear-tile gear-group-card {}",
                        if !avail_units.is_empty() { "is-avail" } else if !mine_units.is_empty() { "is-mine" } else { "is-inuse" }
                    );
                    let gk_toggle = grp.key.clone();
                    let gk_btn = grp.key.clone();
                    let units_len = grp.units.len();
                    let avail_len = avail_units.len();
                    let mine_len = mine_units.len();
                    let in_use_len = in_use_units.len();

                    view! {
                      <div class=card_cls on:click=move |_| {
                          store.expanded_groups.update(|s| {
                              if !s.remove(&gk_toggle) { s.insert(gk_toggle.clone()); }
                          });
                      }>
                        <div style="display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap; width:100%;">
                          <div style="display:flex; align-items:center; gap:10px; min-width:0; flex:1;">
                            <div class="gr-icon">{render_category_icon(&grp.category)}</div>
                            <div style="min-width:0;">
                              <div class="gr-title">
                                {grp.name.clone()}
                                <span class="tag-badge" style="font-size:10.5px; margin-left:4px; background:var(--bg-slot);">{format!("{} ədəd", units_len)}</span>
                              </div>
                              <div class="gr-meta" style="margin-top:4px;">
                                <span class="tag-badge tag-avail"><span class="status-dot green"></span>{format!("{} hazır", avail_len)}</span>
                                {if mine_len > 0 { view! { <span class="tag-badge tag-avail"><span class="status-dot teal"></span>{format!("{} məndə", mine_len)}</span> }.into_any() } else { ().into_any() }}
                                {if in_use_len > 0 { view! { <span class="tag-badge tag-inuse"><span class="status-dot amber"></span>{format!("{} əldə", in_use_len)}</span> }.into_any() } else { ().into_any() }}
                              </div>
                            </div>
                          </div>
                          <div class="gear-group-header-actions">
                            {if bulk && !avail_codes.is_empty() {
                                let codes_clone = avail_codes.clone();
                                let cnt = codes_clone.len();
                                let st = if all_grp_checked { "padding:7px 12px; font-size:11.5px; background:var(--green);" } else { "padding:7px 12px; font-size:11.5px;" };
                                view! {
                                  <button type="button" class="btn-grab-touch" style=st on:click=move |ev| {
                                      ev.stop_propagation();
                                      store.selected_bulk_codes.update(|sel| {
                                          let all_sel = codes_clone.iter().all(|c| sel.contains(c));
                                          for c in &codes_clone {
                                              if all_sel { sel.remove(c); } else { sel.insert(c.clone()); }
                                          }
                                      });
                                      vibrate_short();
                                  }>{if all_grp_checked { "Hamısı seçilib".to_string() } else { format!("+ Seç ({})", cnt) }}</button>
                                }.into_any()
                            } else if let Some(c) = first_avail_code {
                                view! {
                                  <button type="button" class="btn-grab-touch" style="padding:7px 13px; font-size:11.5px;" on:click=move |ev| {
                                      ev.stop_propagation();
                                      grab_one_item(store, c.clone());
                                  }>"1 ədəd götür"</button>
                                }.into_any()
                            } else if let Some(c) = first_mine_code {
                                view! {
                                  <button type="button" class="mg-return-btn" style="padding:7px 12px; font-size:11.5px;" on:click=move |ev| {
                                      ev.stop_propagation();
                                      store.active_sheet.set(ActiveSheet::ReturnItem(c.clone()));
                                  }>"Qaytar"</button>
                                }.into_any()
                            } else if let Some(c) = first_inuse_code {
                                view! {
                                  <button type="button" class="btn-transfer-touch" style="padding:7px 12px; font-size:11.5px;" on:click=move |ev| {
                                      ev.stop_propagation();
                                      store.active_sheet.set(ActiveSheet::Transfer(c.clone()));
                                  }>"Təhvil al"</button>
                                }.into_any()
                            } else {
                                ().into_any()
                            }}
                            <button type="button" class=if is_expanded { "gear-dropdown-btn open" } else { "gear-dropdown-btn" } on:click=move |ev| {
                                ev.stop_propagation();
                                store.expanded_groups.update(|s| {
                                    if !s.remove(&gk_btn) { s.insert(gk_btn.clone()); }
                                });
                            }>
                              <span>{if is_expanded { "Bağla".to_string() } else { format!("Siyahı ({})", units_len) }}</span>
                              <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" style=format!("transform:rotate({}); transition:transform 0.16s;", if is_expanded { "180deg" } else { "0deg" })><path d="m6 9 6 6 6-6"/></svg>
                            </button>
                          </div>
                        </div>

                        {if is_expanded {
                            let units = grp.units.clone();
                            view! {
                              <div class="gear-group-units" on:click=move |ev| ev.stop_propagation()>
                                {units.into_iter().map(|u| {
                                    let u_avail = u.status == "available";
                                    let u_mine = my_id.is_some() && u.current_holder_id.as_deref() == my_id.as_deref();
                                    let u_holder = u.current_holder_id.as_ref().and_then(|hid| users.iter().find(|x| &x.id == hid)).map(|x| x.name.clone());
                                    let u_checked = bulk && u_avail && sel_codes.contains(&u.code);
                                    let uc1 = u.code.clone();
                                    let uc2 = u.code.clone();
                                    view! {
                                      <div class=if u_checked { "gear-unit-row bulk-selected" } else { "gear-unit-row" } on:click=move |_| {
                                          if bulk && u_avail { toggle_code(uc1.clone()); }
                                          else { store.active_sheet.set(ActiveSheet::GearDetail(uc1.clone())); }
                                      }>
                                        <div style="display:flex; align-items:center; gap:8px; min-width:0; flex:1;">
                                          <span class="mono" style="font-weight:700; font-size:12px;">{format!("#{:02}", u.unit_number)}</span>
                                          <span class="gr-code-pill">{u.code.clone()}</span>
                                          {if u_mine {
                                              view! { <span class="tag-badge tag-avail"><span class="status-dot teal"></span>"Məndə"</span> }.into_any()
                                          } else if u_avail {
                                              view! { <span class="tag-badge tag-avail"><span class="status-dot green"></span>"Hazır"</span> }.into_any()
                                          } else {
                                              let h_short = u_holder.as_deref().map(first_word).unwrap_or_else(|| "Əldə".to_string());
                                              view! { <span class="tag-badge tag-inuse"><span class="status-dot amber"></span>{h_short}</span> }.into_any()
                                          }}
                                        </div>
                                        {if bulk && u_avail {
                                            view! { <button type="button" class="btn-grab-touch" style=if u_checked { "padding:5px 10px; font-size:11px; background:var(--green);" } else { "padding:5px 10px; font-size:11px;" } on:click=move |ev| { ev.stop_propagation(); toggle_code(uc2.clone()); }>{if u_checked { "Seçildi" } else { "+ Seç" }}</button> }.into_any()
                                        } else if u_mine {
                                            view! { <button type="button" class="mg-return-btn" style="padding:5px 10px; font-size:11px;" on:click=move |ev| { ev.stop_propagation(); store.active_sheet.set(ActiveSheet::ReturnItem(uc2.clone())); }>"Qaytar"</button> }.into_any()
                                        } else if u_avail {
                                            view! { <button type="button" class="btn-grab-touch" style="padding:5px 11px; font-size:11px;" on:click=move |ev| { ev.stop_propagation(); grab_one_item(store, uc2.clone()); }>"Götür"</button> }.into_any()
                                        } else {
                                            view! { <button type="button" class="btn-transfer-touch" style="padding:5px 10px; font-size:11px;" on:click=move |ev| { ev.stop_propagation(); store.active_sheet.set(ActiveSheet::Transfer(uc2.clone())); }>"Təhvil al"</button> }.into_any()
                                        }}
                                      </div>
                                    }
                                }).collect_view()}
                              </div>
                            }.into_any()
                        } else {
                            ().into_any()
                        }}
                      </div>
                    }.into_any()
                }).collect_view().into_any()
            }}
          </div>
        </section>
    }
}
