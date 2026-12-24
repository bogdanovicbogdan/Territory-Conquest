use serde::{Deserialize, Serialize};

use crate::models::lobby::{MatchStateDto, PlayerProfile};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct HexCoord {
    pub q: i32,
    pub r: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildingDto {
    pub id: String,
    pub kind: String,
    pub bonus: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionDto {
    pub id: String,
    pub name: String,
    pub color: String,
    pub bonus_supply: i64,
    pub owner_id: Option<String>,
    pub owner_slot: Option<String>,
    pub total_fields: usize,
    pub is_fully_controlled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDto {
    pub id: String,
    pub name: String,
    pub q: i32,
    pub r: i32,
    pub region_id: String,
    pub terrain: String,
    pub terrain_cost: i64,
    pub defense_multiplier: f64,
    pub troops: i64,
    pub is_city: bool,
    pub is_capital: bool,
    pub owner_id: Option<String>,
    pub owner_slot: Option<String>,
    pub owner_color: Option<String>,
    pub owner_name: Option<String>,
    pub building: Option<BuildingDto>,
    pub neighbors: Vec<String>,
    pub shield_ttl_ms: Option<i64>,
    pub lock_ttl_ms: Option<i64>,
    pub is_connected: bool,
    pub is_isolated: bool,
    pub grace_ttl_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameMapSnapshot {
    pub match_state: MatchStateDto,
    pub players: Vec<PlayerProfile>,
    pub regions: Vec<RegionDto>,
    pub fields: Vec<FieldDto>,
    pub lakes: Vec<HexCoord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildRequest {
    pub field_id: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildResponse {
    pub field_id: String,
    pub building: BuildingDto,
    pub remaining_troops: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemolishRequest {
    pub field_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemolishResponse {
    pub field_id: String,
    pub removed_kind: String,
    pub troops: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttackRequest {
    pub from_id: String,
    pub to_id: String,
    pub troops: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttackAcceptedResponse {
    pub battle_id: String,
    pub from_id: String,
    pub to_id: String,
    pub sent_troops: i64,
    pub duration_ms: u64,
    pub broke_shield: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchLeaderboardEntry {
    pub player_id: String,
    pub username: String,
    pub color: String,
    pub slot: String,
    pub fields_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalLeaderboardEntry {
    pub username: String,
    pub capitals_captured: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaderboardResponse {
    pub match_fields: Vec<MatchLeaderboardEntry>,
    pub global_capitals: Vec<GlobalLeaderboardEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarchRequest {
    pub from_id: String,
    pub to_id: String,
    pub troops: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarchAcceptedResponse {
    pub march_id: String,
    pub from_id: String,
    pub to_id: String,
    pub path: Vec<String>,
    pub total_cost: f64,
    pub troops: i64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutePreview {
    pub mode: String,
    pub from_id: String,
    pub to_id: String,
    pub field_ids: Vec<String>,
    pub total_cost: f64,
    pub estimated_duration_ms: u64,
    pub reachable: bool,
}
