export interface PlayerProfile {
  id: string;
  username: string;
  color: string;
  slot: string;
  ready: boolean;
}

export interface JoinLobbyResponse {
  player: PlayerProfile;
  session_token: string;
}

export interface GamePreset {
  id: string;
  name: string;
  shield_city_sec: number;
  shield_field_sec: number;
  supply_tick_sec: number;
  match_duration_sec: number;
  starting_troops: number;
}

export interface UpsertPresetRequest {
  name: string;
  shield_city_sec: number;
  shield_field_sec: number;
  supply_tick_sec: number;
  match_duration_sec: number;
  starting_troops: number;
}

export interface MatchStateDto {
  status: 'lobby' | 'running' | 'finished';
  active_preset_id: string;
  started_at: number | null;
  remaining_sec: number | null;
  next_supply_in_sec: number | null;
  winner_id: string | null;
  winner_name: string | null;
  win_reason: string | null;
}

export interface LobbyStateResponse {
  match_state: MatchStateDto;
  players: PlayerProfile[];
  presets: GamePreset[];
}

export interface HexCoord {
  q: number;
  r: number;
}

export interface BuildingDto {
  id: string;
  kind: 'factory' | 'fort';
  bonus: number;
}

export interface RegionDto {
  id: string;
  name: string;
  color: string;
  bonus_supply: number;
  owner_id: string | null;
  owner_slot: string | null;
  total_fields: number;
  is_fully_controlled: boolean;
}

export interface FieldDto {
  id: string;
  name: string;
  q: number;
  r: number;
  region_id: string;
  terrain: 'plain' | 'forest' | 'mountain';
  terrain_cost: number;
  defense_multiplier: number;
  troops: number;
  is_city: boolean;
  is_capital: boolean;
  owner_id: string | null;
  owner_slot: string | null;
  owner_color: string | null;
  owner_name: string | null;
  building: BuildingDto | null;
  neighbors: string[];
  shield_ttl_ms: number | null;
  lock_ttl_ms: number | null;
  is_connected: boolean;
  is_isolated: boolean;
  grace_ttl_ms: number | null;
}

export interface GameMapSnapshot {
  match_state: MatchStateDto;
  players: PlayerProfile[];
  regions: RegionDto[];
  fields: FieldDto[];
  lakes: HexCoord[];
}

export interface RoutePreview {
  mode: 'transport' | 'attack';
  from_id: string;
  to_id: string;
  field_ids: string[];
  total_cost: number;
  estimated_duration_ms: number;
  reachable: boolean;
}

export interface MatchLeaderboardEntry {
  player_id: string;
  username: string;
  color: string;
  slot: string;
  fields_count: number;
}

export interface GlobalLeaderboardEntry {
  username: string;
  capitals_captured: number;
}

export interface LeaderboardResponse {
  match_fields: MatchLeaderboardEntry[];
  global_capitals: GlobalLeaderboardEntry[];
}

export interface AttackAcceptedResponse {
  battle_id: string;
  from_id: string;
  to_id: string;
  sent_troops: number;
  duration_ms: number;
  broke_shield: boolean;
}

export interface MarchAcceptedResponse {
  march_id: string;
  from_id: string;
  to_id: string;
  path: string[];
  total_cost: number;
  troops: number;
  duration_ms: number;
}

export type GameEventEnvelope =
  | {
      timestamp_ms: number;
      type: 'LobbyUpdated';
      data: { action: string; player_count: number };
    }
  | {
      timestamp_ms: number;
      type: 'MatchStarted';
      data: { preset_id: string; match_duration_sec: number; supply_tick_sec: number };
    }
  | { timestamp_ms: number; type: 'MatchReset' }
  | {
      timestamp_ms: number;
      type: 'BuildingConstructed';
      data: {
        field_id: string;
        player_id: string;
        player_name: string;
        kind: string;
        remaining_troops: number;
      };
    }
  | {
      timestamp_ms: number;
      type: 'BuildingDemolished';
      data: {
        field_id: string;
        player_id: string;
        player_name: string;
        kind: string;
        troops: number;
      };
    }
  | {
      timestamp_ms: number;
      type: 'BattleStarted';
      data: {
        battle_id: string;
        from_id: string;
        to_id: string;
        attacker_id: string;
        attacker_name: string;
        attacker_slot: string;
        attacker_color: string;
        sent_troops: number;
        duration_ms: number;
      };
    }
  | {
      timestamp_ms: number;
      type: 'BattleResolved';
      data: {
        battle_id: string;
        from_id: string;
        to_id: string;
        to_name: string;
        attacker_id: string;
        attacker_name: string;
        conquered: boolean;
        new_owner_id: string | null;
        new_owner_name: string | null;
        new_owner_slot: string | null;
        troops_left: number;
        shield_ttl_sec: number | null;
        is_capital: boolean;
      };
    }
  | {
      timestamp_ms: number;
      type: 'ShieldBroken';
      data: { field_id: string; player_id: string; player_name: string };
    }
  | {
      timestamp_ms: number;
      type: 'TroopsMarching';
      data: {
        march_id: string;
        player_id: string;
        player_name: string;
        from_id: string;
        to_id: string;
        path: string[];
        troops: number;
        duration_ms: number;
      };
    }
  | {
      timestamp_ms: number;
      type: 'TroopsArrived';
      data: {
        march_id: string;
        player_id: string;
        from_id: string;
        to_id: string;
        landed_id: string | null;
        troops: number;
      };
    }
  | {
      timestamp_ms: number;
      type: 'SupplyTickProcessed';
      data: { tick_number: number; updates_count: number; isolated_fields: number };
    }
  | {
      timestamp_ms: number;
      type: 'MatchEnded';
      data: { winner_id: string | null; winner_name: string | null; reason: string };
    };

export interface ActiveBattleOverlay {
  battle_id: string;
  from_id: string;
  to_id: string;
  attacker_name: string;
  attacker_color: string;
  sent_troops: number;
  started_at: number;
  duration_ms: number;
}

export interface ActiveMarchOverlay {
  march_id: string;
  player_name: string;
  path: string[];
  troops: number;
  started_at: number;
  duration_ms: number;
}
