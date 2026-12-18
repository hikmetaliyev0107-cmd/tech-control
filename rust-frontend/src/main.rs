mod api;
mod app;
mod bridge;
mod components;
mod icons;
mod state;

use app::App;
use wasm_bindgen::JsCast;

pub fn main() {
    console_error_panic_hook::set_once();
    let root = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("tc-app-root"))
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(el) = root {
        leptos::mount::mount_to(el, App).forget();
    } else {
        leptos::mount::mount_to_body(App);
    }
}
