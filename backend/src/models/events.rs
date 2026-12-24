use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope {
    pub timestamp_ms: u64,
    #[serde(flatten)]
    pub event: GameEvent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum GameEvent {
    LobbyUpdated {
        action: String,
        player_count: usize,
    },
    MatchStarted {
        preset_id: String,
        match_duration_sec: u64,
        supply_tick_sec: u64,
    },
    MatchReset,
    BuildingConstructed {
        field_id: String,
        player_id: String,
        player_name: String,
        kind: String,
        remaining_troops: i64,
    },
    BuildingDemolished {
        field_id: String,
        player_id: String,
        player_name: String,
        kind: String,
        troops: i64,
    },
    BattleStarted {
        battle_id: String,
        from_id: String,
        to_id: String,
        attacker_id: String,
        attacker_name: String,
        attacker_slot: String,
        attacker_color: String,
        sent_troops: i64,
        duration_ms: u64,
    },
    BattleResolved {
        battle_id: String,
        from_id: String,
        to_id: String,
        to_name: String,
        attacker_id: String,
        attacker_name: String,
        conquered: bool,
        new_owner_id: Option<String>,
        new_owner_name: Option<String>,
        new_owner_slot: Option<String>,
        troops_left: i64,
        shield_ttl_sec: Option<u64>,
        is_capital: bool,
    },
    ShieldBroken {
        field_id: String,
        player_id: String,
        player_name: String,
    },
    TroopsMarching {
        march_id: String,
        player_id: String,
        player_name: String,
        from_id: String,
        to_id: String,
        path: Vec<String>,
        troops: i64,
        duration_ms: u64,
    },
    TroopsArrived {
        march_id: String,
        player_id: String,
        from_id: String,
        to_id: String,
        landed_id: Option<String>,
        troops: i64,
    },
    SupplyTickProcessed {
        tick_number: u64,
        updates_count: usize,
        isolated_fields: usize,
    },
    MatchEnded {
        winner_id: Option<String>,
        winner_name: Option<String>,
        reason: String,
    },
}
