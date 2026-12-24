use std::collections::{HashMap, HashSet};

use leptos::prelude::*;
use tech_control_shared::{
    AppStateDto, ChatChannelMetaDto, ChatMessageDto, KitItemDto, UserDto,
};
use web_sys::Blob;

use crate::bridge::tc_get_theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Catalog,
    People,
    Kits,
    Studios,
    Damages,
    Chat,
    History,
    Admin,
}

impl ActiveTab {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::People => "people",
            Self::Kits => "kits",
            Self::Studios => "studios",
            Self::Damages => "damages",
            Self::Chat => "chat",
            Self::History => "history",
            Self::Admin => "admin",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum ActiveSheet {
    None,
    ReturnItem(String),
    BulkReturn,
    Transfer(String),
    ReportDamage,
    CreateKit,
    AddGear,
    GearDetail(String),
    ManageGear,
    Profile,
    EditUsers,
    ChatGearPicker,
    KitReturn(String),
    KitAddItem(String),
    MobileMore,
    ConfirmCheckout(String),
    ConfirmBulkCheckout(Vec<String>),
}

#[derive(Clone, PartialEq, Eq)]
pub struct ToastState {
    pub visible: bool,
    pub msg: String,
    pub kind: String,
}

impl Default for ToastState {
    fn default() -> Self {
        Self {
            visible: false,
            msg: String::new(),
            kind: "success".to_string(),
        }
    }
}

#[derive(Clone)]
pub struct PendingChatMedia {
    pub blob: Blob,
    pub kind: String,
    pub name: String,
    pub size: usize,
    pub preview_url: String,
}

#[derive(Clone)]
pub struct PendingChatGear {
    pub code: String,
    pub name: String,
}

#[derive(Clone, Copy)]
pub struct AppStore {
    pub app_state: RwSignal<AppStateDto>,
    pub cached_users: RwSignal<Vec<UserDto>>,
    pub current_user: RwSignal<Option<UserDto>>,
    pub auth_token: RwSignal<Option<String>>,
    pub active_tab: RwSignal<ActiveTab>,
    pub active_sheet: RwSignal<ActiveSheet>,
    pub toast: RwSignal<ToastState>,
    pub toast_seq: RwSignal<u64>,
    pub theme: RwSignal<String>,
    pub install_available: RwSignal<bool>,
    pub is_standalone: RwSignal<bool>,
    pub splash_connecting: RwSignal<bool>,

    // Catalog
    pub catalog_cat: RwSignal<String>,
    pub catalog_search: RwSignal<String>,
    pub bulk_select_mode: RwSignal<bool>,
    pub selected_bulk_codes: RwSignal<HashSet<String>>,
    pub expanded_groups: RwSignal<HashSet<String>>,

    // Chat
    pub chat_channel: RwSignal<String>,
    pub chat_messages: RwSignal<Vec<ChatMessageDto>>,
    pub chat_channels_meta: RwSignal<HashMap<String, ChatChannelMetaDto>>,
    pub seen_map: RwSignal<HashMap<String, String>>,
    pub chat_attach_open: RwSignal<bool>,
    pub pending_chat_media: RwSignal<Option<PendingChatMedia>, LocalStorage>,
    pub pending_chat_gear: RwSignal<Option<PendingChatGear>>,
    pub voice_rec_active: RwSignal<bool>,
    pub voice_rec_seconds: RwSignal<i64>,

    // Kit create/edit builder
    pub kit_builder_selected: RwSignal<Vec<KitItemDto>>,

    // Cached state signature
    pub last_sig: RwSignal<String>,
}

impl AppStore {
    pub fn new(
        cached_users: Vec<UserDto>,
        current_user: Option<UserDto>,
        auth_token: Option<String>,
        seen_map: HashMap<String, String>,
        is_standalone: bool,
    ) -> Self {
        Self {
            app_state: RwSignal::new(AppStateDto::default()),
            cached_users: RwSignal::new(cached_users),
            current_user: RwSignal::new(current_user),
            auth_token: RwSignal::new(auth_token),
            active_tab: RwSignal::new(ActiveTab::Catalog),
            active_sheet: RwSignal::new(ActiveSheet::None),
            toast: RwSignal::new(ToastState::default()),
            toast_seq: RwSignal::new(0),
            theme: RwSignal::new(tc_get_theme()),
            install_available: RwSignal::new(false),
            is_standalone: RwSignal::new(is_standalone),
            splash_connecting: RwSignal::new(false),
            catalog_cat: RwSignal::new("all".to_string()),
            catalog_search: RwSignal::new(String::new()),
            bulk_select_mode: RwSignal::new(false),
            selected_bulk_codes: RwSignal::new(HashSet::new()),
            expanded_groups: RwSignal::new(HashSet::new()),
            chat_channel: RwSignal::new("general".to_string()),
            chat_messages: RwSignal::new(Vec::new()),
            chat_channels_meta: RwSignal::new(HashMap::new()),
            seen_map: RwSignal::new(seen_map),
            chat_attach_open: RwSignal::new(false),
            pending_chat_media: RwSignal::new_local(None),
            pending_chat_gear: RwSignal::new(None),
            voice_rec_active: RwSignal::new(false),
            voice_rec_seconds: RwSignal::new(0),
            kit_builder_selected: RwSignal::new(Vec::new()),
            last_sig: RwSignal::new(String::new()),
        }
    }

    pub fn show_toast(&self, msg: impl Into<String>, kind: &str) {
        let seq = self.toast_seq.get_untracked() + 1;
        self.toast_seq.set(seq);
        self.toast.set(ToastState {
            visible: true,
            msg: msg.into(),
            kind: kind.to_string(),
        });
        let toast_sig = self.toast;
        let seq_sig = self.toast_seq;
        leptos::task::spawn_local(async move {
            sleep_ms(3200).await;
            if seq_sig.get_untracked() == seq {
                toast_sig.update(|t| t.visible = false);
            }
        });
    }

    pub fn close_sheets(&self) {
        self.active_sheet.set(ActiveSheet::None);
    }

    pub fn switch_tab(&self, tab: ActiveTab) {
        self.active_tab.set(tab);
        crate::bridge::vibrate_short();
        crate::bridge::tc_scroll_top();
    }
}

pub async fn sleep_ms(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}
