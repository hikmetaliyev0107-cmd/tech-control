use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const APP_VERSION: &str = "19.0";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UserDto {
    pub id: String,
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub has_password: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LoginUserDto {
    pub id: String,
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub has_password: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LoginUsersResponse {
    pub success: bool,
    pub users: Vec<LoginUserDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StudioDto {
    pub id: String,
    #[serde(default)]
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ItemDto {
    pub id: String,
    pub code: String,
    pub category: String,
    pub name: String,
    pub unit_number: i64,
    pub total_units: i64,
    #[serde(default)]
    pub home_location: Option<String>,
    #[serde(default)]
    pub current_location: Option<String>,
    #[serde(default)]
    pub is_stationary: bool,
    #[serde(default)]
    pub current_holder_id: Option<String>,
    pub status: String,
    #[serde(default)]
    pub condition: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub photo_url: Option<String>,
    #[serde(default)]
    pub last_action_date: Option<String>,
    #[serde(default)]
    pub last_action_by: Option<String>,
    #[serde(default)]
    pub active_kit_id: Option<String>,
    #[serde(default)]
    pub active_kit_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KitItemDto {
    pub category: String,
    pub model_name: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MissingKitItemDto {
    pub model: String,
    pub needed: i64,
    pub available: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KitDto {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub created_by: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub items: Vec<KitItemDto>,
    #[serde(default)]
    pub is_available: bool,
    #[serde(default)]
    pub missing_items: Vec<MissingKitItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DamageDto {
    pub id: String,
    pub item_code: String,
    pub item_name: String,
    #[serde(default)]
    pub unit_number: Option<i64>,
    #[serde(default)]
    pub reported_by_id: Option<String>,
    #[serde(default)]
    pub reported_by_name: Option<String>,
    #[serde(default)]
    pub responsible_user_id: Option<String>,
    #[serde(default)]
    pub responsible_user_name: Option<String>,
    pub severity: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub photo_url: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub resolved: bool,
    #[serde(default)]
    pub resolved_at: Option<String>,
    #[serde(default)]
    pub resolved_by: Option<String>,
    #[serde(default)]
    pub resolve_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HistoryDto {
    pub id: String,
    pub action: String,
    #[serde(default)]
    pub item_code: Option<String>,
    #[serde(default)]
    pub item_name: Option<String>,
    #[serde(default)]
    pub unit_number: Option<i64>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub user_name: Option<String>,
    #[serde(default)]
    pub from_user_id: Option<String>,
    #[serde(default)]
    pub from_user_name: Option<String>,
    #[serde(default)]
    pub to_user_id: Option<String>,
    #[serde(default)]
    pub to_user_name: Option<String>,
    #[serde(default)]
    pub from_location: Option<String>,
    #[serde(default)]
    pub studio_name: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatMetaDto {
    pub total: i64,
    #[serde(default)]
    pub latest_id: String,
    #[serde(default)]
    pub latest_at: String,
    #[serde(default)]
    pub latest_sender_id: String,
    #[serde(default)]
    pub latest_channel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct StatsDto {
    pub total: usize,
    pub in_use: usize,
    pub available: usize,
    pub damaged: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct AppStateDto {
    pub app_version: String,
    #[serde(default)]
    pub runtime: String,
    #[serde(default)]
    pub studios: Vec<StudioDto>,
    #[serde(default)]
    pub users: Vec<UserDto>,
    #[serde(default)]
    pub items: Vec<ItemDto>,
    #[serde(default)]
    pub kits: Vec<KitDto>,
    #[serde(default)]
    pub damages: Vec<DamageDto>,
    #[serde(default)]
    pub history: Vec<HistoryDto>,
    #[serde(default)]
    pub chat_meta: Option<ChatMetaDto>,
    #[serde(default)]
    pub stats: StatsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatMessageDto {
    pub id: String,
    pub channel: String,
    pub sender_id: String,
    pub sender_name: String,
    #[serde(default)]
    pub sender_role: String,
    #[serde(default)]
    pub sender_avatar: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub photo_url: Option<String>,
    #[serde(default)]
    pub item_code: Option<String>,
    #[serde(default)]
    pub item_name: Option<String>,
    #[serde(default)]
    pub media_type: Option<String>,
    #[serde(default)]
    pub media_url: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub file_size: i64,
    #[serde(default)]
    pub duration_sec: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ChatChannelMetaDto {
    pub count: i64,
    #[serde(default)]
    pub last_at: Option<String>,
    #[serde(default)]
    pub last_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ChatListResponse {
    pub success: bool,
    pub channel: String,
    #[serde(default)]
    pub messages: Vec<ChatMessageDto>,
    #[serde(default)]
    pub channels_meta: HashMap<String, ChatChannelMetaDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginReq {
    pub user_id: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub success: bool,
    pub token: String,
    pub first_setup: bool,
    pub user: UserDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeResponse {
    pub success: bool,
    pub user: UserDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePasswordReq {
    #[serde(default)]
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminResetPasswordReq {
    pub target_user_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckoutReq {
    pub item_code: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoverReq {
    pub item_code: String,
    #[serde(default)]
    pub from_user_id: Option<String>,
    #[serde(default)]
    pub to_user_id: String,
    #[serde(default = "default_true")]
    pub condition_confirmed: bool,
    #[serde(default)]
    pub damage_note: String,
    #[serde(default)]
    pub damage_photo_url: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReturnReq {
    pub item_code: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default = "default_studio")]
    pub studio_id: String,
    #[serde(default = "default_good")]
    pub condition_status: String,
    #[serde(default)]
    pub damage_note: String,
    #[serde(default)]
    pub damage_photo_url: Option<String>,
}

fn default_studio() -> String {
    "s1".to_string()
}

fn default_good() -> String {
    "good".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkCheckoutReq {
    pub item_codes: Vec<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkReturnReq {
    pub item_codes: Vec<String>,
    #[serde(default = "default_studio")]
    pub studio_id: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkHandoverReq {
    pub item_codes: Vec<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitCheckoutReq {
    pub kit_id: String,
    #[serde(default)]
    pub user_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitReturnReq {
    pub kit_id: String,
    #[serde(default = "default_studio")]
    pub studio_id: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolveDamageReq {
    pub damage_id: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateKitReq {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_kit_icon")]
    pub icon: String,
    #[serde(default)]
    pub user_id: String,
    pub items: Vec<KitItemDto>,
}

fn default_kit_icon() -> String {
    "🎒".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitAddItemsReq {
    pub items: Vec<KitItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitRemoveItemReq {
    pub model_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateItemReq {
    pub name: String,
    pub category: String,
    pub code_prefix: String,
    #[serde(default = "default_one")]
    pub count: i64,
    #[serde(default = "default_studio")]
    pub home_location: String,
    #[serde(default)]
    pub is_stationary: bool,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub user_id: String,
}

fn default_one() -> i64 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateItemStatusReq {
    pub item_code: String,
    pub status: String,
    #[serde(default = "default_good")]
    pub condition: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub user_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserUpdateEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateUsersReq {
    pub users: Vec<UserUpdateEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendChatReq {
    #[serde(default = "default_general")]
    pub channel: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub photo_url: Option<String>,
    #[serde(default)]
    pub media_type: Option<String>,
    #[serde(default)]
    pub media_url: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub file_size: i64,
    #[serde(default)]
    pub duration_sec: i64,
    #[serde(default)]
    pub item_code: Option<String>,
    #[serde(default)]
    pub item_name: Option<String>,
}

fn default_general() -> String {
    "general".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiOk {
    pub success: bool,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub count: Option<usize>,
    #[serde(default)]
    pub kit_id: Option<String>,
    #[serde(default)]
    pub codes: Option<Vec<String>>,
    #[serde(default)]
    pub deleted_id: Option<String>,
    #[serde(default)]
    pub units_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadPhotoResponse {
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadMediaResponse {
    pub success: bool,
    pub url: String,
    pub media_type: String,
    pub file_name: String,
    pub file_size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemHistoryResponse {
    pub success: bool,
    pub item_code: String,
    pub history: Vec<HistoryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendChatResponse {
    pub success: bool,
    pub message_obj: ChatMessageDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiErrorBody {
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub message: String,
}
