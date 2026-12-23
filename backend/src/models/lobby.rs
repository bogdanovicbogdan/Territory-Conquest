use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlayerProfile {
    pub id: String,
    pub username: String,
    pub color: String,
    pub slot: String,
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoinLobbyRequest {
    pub username: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoinLobbyResponse {
    pub player: PlayerProfile,
    pub session_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePlayerRequest {
    pub username: Option<String>,
    pub color: Option<String>,
    pub ready: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamePreset {
    pub id: String,
    pub name: String,
    pub shield_city_sec: u64,
    pub shield_field_sec: u64,
    pub supply_tick_sec: u64,
    pub match_duration_sec: u64,
    pub starting_troops: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertPresetRequest {
    pub name: String,
    pub shield_city_sec: u64,
    pub shield_field_sec: u64,
    pub supply_tick_sec: u64,
    pub match_duration_sec: u64,
    pub starting_troops: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetActivePresetRequest {
    pub preset_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchStateDto {
    pub status: String,
    pub active_preset_id: String,
    pub started_at: Option<u64>,
    pub remaining_sec: Option<i64>,
    pub next_supply_in_sec: Option<i64>,
    pub winner_id: Option<String>,
    pub winner_name: Option<String>,
    pub win_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LobbyStateResponse {
    pub match_state: MatchStateDto,
    pub players: Vec<PlayerProfile>,
    pub presets: Vec<GamePreset>,
}
