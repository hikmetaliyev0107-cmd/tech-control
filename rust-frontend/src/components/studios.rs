use leptos::prelude::*;

use crate::state::AppStore;

#[component]
pub fn StudiosTab(store: AppStore) -> impl IntoView {
    view! {
        <section id="tab-studios" class="tab-pane active">
          <div style="font-size: 13px; color: var(--text-muted); margin-bottom: 12px;">
            "🏢 Məkanlarda hazırda yerləşən və stasionar quraşdırılmış texnikalar:"
          </div>
          <div id="studios-container">
            {move || {
                let st = store.app_state.get();
                st.studios.into_iter().map(|s| {
                    let in_studio_cnt = st.items.iter()
                        .filter(|i| i.current_location.as_deref() == Some(s.id.as_str()) && i.status != "in_use")
                        .count();
                    let stationary_cnt = st.items.iter()
                        .filter(|i| i.home_location.as_deref() == Some(s.id.as_str()) && i.is_stationary)
                        .count();

                    view! {
                      <div class="employee-card">
                        <div style="display:flex; justify-content:space-between; align-items:center;">
                          <div style="font-size:16px; font-weight:900;">{s.name.clone()}</div>
                          <div class="emp-gear-count">{format!("{} avadanlıq", in_studio_cnt)}</div>
                        </div>
                        <div style="font-size:12px; color:var(--text-muted); margin-top:2px;">{s.description.clone()}</div>
                        {if s.id == "s2" {
                            view! { <div style="font-size:11px; color:var(--orange); font-weight:800; margin-top:4px;">"📌 4 Ədəd Kamera Ştativi Daimi Buradadır"</div> }.into_any()
                        } else if stationary_cnt > 0 {
                            view! { <div style="font-size:11px; color:var(--blue); font-weight:800; margin-top:4px;">{format!("📌 {} ədəd stasionar quraşdırılmış texnika", stationary_cnt)}</div> }.into_any()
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
