use std::collections::{HashMap, HashSet};

use axum::http::HeaderMap;
use redis::{AsyncCommands, aio::MultiplexedConnection};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::lobby::{
        GamePreset, JoinLobbyRequest, JoinLobbyResponse, LobbyStateResponse, MatchStateDto,
        PlayerProfile, UpdatePlayerRequest, UpsertPresetRequest,
    },
};

const PLAYER_TTL_SEC: i64 = 7200;
const SLOTS: [&str; 4] = ["P1", "P2", "P3", "P4"];

fn player_key(id: &str) -> String {
    format!("player:{id}")
}

fn session_key(token: &str) -> String {
    format!("session:{token}")
}

fn preset_key(id: &str) -> String {
    format!("preset:{id}")
}

pub async fn ensure_default_presets(conn: &mut MultiplexedConnection) -> Result<(), AppError> {
    let count: usize = conn.scard("presets").await?;
    if count == 0 {
        let standard = GamePreset {
            id: "standard".to_string(),
            name: "Standardni Meč".to_string(),
            shield_city_sec: 45,
            shield_field_sec: 8,
            supply_tick_sec: 25,
            match_duration_sec: 900,
            starting_troops: 12,
        };
        let blitz = GamePreset {
            id: "blitz".to_string(),
            name: "Brzi Demo (Blitz)".to_string(),
            shield_city_sec: 20,
            shield_field_sec: 6,
            supply_tick_sec: 12,
            match_duration_sec: 300,
            starting_troops: 14,
        };
        save_preset(conn, &standard).await?;
        save_preset(conn, &blitz).await?;
    }

    let match_exists: bool = conn.exists("match:state").await?;
    if !match_exists {
        let active_id = if conn.sismember::<_, _, bool>("presets", "standard").await? {
            "standard".to_string()
        } else {
            let ids: Vec<String> = conn.smembers("presets").await?;
            ids.into_iter()
                .next()
                .unwrap_or_else(|| "standard".to_string())
        };
        redis::cmd("HSET")
            .arg("match:state")
            .arg("status")
            .arg("lobby")
            .arg("active_preset_id")
            .arg(active_id)
            .query_async::<()>(conn)
            .await?;
    }

    Ok(())
}

async fn save_preset(
    conn: &mut MultiplexedConnection,
    preset: &GamePreset,
) -> Result<(), AppError> {
    let key = preset_key(&preset.id);
    redis::cmd("HSET")
        .arg(&key)
        .arg("name")
        .arg(&preset.name)
        .arg("shield_city_sec")
        .arg(preset.shield_city_sec)
        .arg("shield_field_sec")
        .arg(preset.shield_field_sec)
        .arg("supply_tick_sec")
        .arg(preset.supply_tick_sec)
        .arg("match_duration_sec")
        .arg(preset.match_duration_sec)
        .arg("starting_troops")
        .arg(preset.starting_troops)
        .query_async::<()>(conn)
        .await?;
    conn.sadd::<_, _, ()>("presets", &preset.id).await?;
    Ok(())
}

fn validate_preset_req(req: &UpsertPresetRequest) -> Result<(), AppError> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 40 {
        return Err(AppError::bad_request(
            "INVALID_PRESET_NAME",
            "Naziv preseta mora imati između 1 i 40 karaktera.",
        ));
    }
    if req.shield_city_sec < 3 || req.shield_city_sec > 300 {
        return Err(AppError::bad_request(
            "INVALID_PRESET_VALUE",
            "Štit grada mora biti između 3 i 300 sekundi.",
        ));
    }
    if req.shield_field_sec < 2 || req.shield_field_sec > 120 {
        return Err(AppError::bad_request(
            "INVALID_PRESET_VALUE",
            "Štit polja mora biti između 2 i 120 sekundi.",
        ));
    }
    if req.supply_tick_sec < 5 || req.supply_tick_sec > 120 {
        return Err(AppError::bad_request(
            "INVALID_PRESET_VALUE",
            "Supply Tick mora biti između 5 i 120 sekundi.",
        ));
    }
    if req.match_duration_sec < 60 || req.match_duration_sec > 7200 {
        return Err(AppError::bad_request(
            "INVALID_PRESET_VALUE",
            "Trajanje meča mora biti između 60 i 7200 sekundi.",
        ));
    }
    if req.starting_troops < 8 || req.starting_troops > 50 {
        return Err(AppError::bad_request(
            "INVALID_PRESET_VALUE",
            "Početni broj trupa u prestonici mora biti između 8 i 50.",
        ));
    }
    Ok(())
}

fn parse_preset(id: String, map: HashMap<String, String>) -> Option<GamePreset> {
    if map.is_empty() {
        return None;
    }
    Some(GamePreset {
        id,
        name: map.get("name")?.clone(),
        shield_city_sec: map.get("shield_city_sec")?.parse().ok()?,
        shield_field_sec: map.get("shield_field_sec")?.parse().ok()?,
        supply_tick_sec: map.get("supply_tick_sec")?.parse().ok()?,
        match_duration_sec: map.get("match_duration_sec")?.parse().ok()?,
        starting_troops: map.get("starting_troops")?.parse().ok()?,
    })
}

fn parse_player(id: String, map: &HashMap<String, String>) -> Option<PlayerProfile> {
    if map.is_empty() {
        return None;
    }
    Some(PlayerProfile {
        id,
        username: map.get("username")?.clone(),
        color: map.get("color")?.clone(),
        slot: map.get("slot")?.clone(),
        ready: map.get("ready").map(|v| v == "true").unwrap_or(false),
    })
}

pub async fn get_match_state(conn: &mut MultiplexedConnection) -> Result<MatchStateDto, AppError> {
    let map: HashMap<String, String> = conn.hgetall("match:state").await?;
    let status = map
        .get("status")
        .cloned()
        .unwrap_or_else(|| "lobby".to_string());
    let active_preset_id = map
        .get("active_preset_id")
        .cloned()
        .unwrap_or_else(|| "standard".to_string());
    let started_at = map.get("started_at").and_then(|v| v.parse::<u64>().ok());

    let (remaining_sec, next_supply_in_sec) = if status == "running" {
        let timer_ttl: i64 = conn.ttl("match:timer").await?;
        let supply_ttl: i64 = conn.ttl("supply:next_tick").await?;
        (
            if timer_ttl >= 0 {
                Some(timer_ttl)
            } else {
                Some(0)
            },
            if supply_ttl >= 0 {
                Some(supply_ttl)
            } else {
                Some(0)
            },
        )
    } else {
        (None, None)
    };

    Ok(MatchStateDto {
        status,
        active_preset_id,
        started_at,
        remaining_sec,
        next_supply_in_sec,
        winner_id: map.get("winner_id").filter(|s| !s.is_empty()).cloned(),
        winner_name: map.get("winner_name").filter(|s| !s.is_empty()).cloned(),
        win_reason: map.get("win_reason").filter(|s| !s.is_empty()).cloned(),
    })
}

pub async fn list_players(
    conn: &mut MultiplexedConnection,
) -> Result<Vec<PlayerProfile>, AppError> {
    let ids: Vec<String> = conn.smembers("lobby:players").await?;
    let mut players = Vec::new();
    for id in ids {
        let map: HashMap<String, String> = conn.hgetall(player_key(&id)).await?;
        if let Some(p) = parse_player(id.clone(), &map) {
            players.push(p);
        } else {
            let _: () = conn.srem("lobby:players", &id).await?;
        }
    }
    players.sort_by(|a, b| a.slot.cmp(&b.slot));
    Ok(players)
}

pub async fn get_player(
    conn: &mut MultiplexedConnection,
    id: &str,
) -> Result<PlayerProfile, AppError> {
    let map: HashMap<String, String> = conn.hgetall(player_key(id)).await?;
    parse_player(id.to_string(), &map)
        .ok_or_else(|| AppError::NotFound(format!("Igrač '{id}' nije pronađen.")))
}

pub async fn join_lobby(
    conn: &mut MultiplexedConnection,
    req: JoinLobbyRequest,
) -> Result<JoinLobbyResponse, AppError> {
    let match_state = get_match_state(conn).await?;
    if match_state.status != "lobby" {
        return Err(AppError::conflict(
            "MATCH_ALREADY_STARTED",
            "Partija je već u toku. Sačekaj reset lobija.",
            None,
        ));
    }

    let username = req.username.trim().to_string();
    if username.is_empty() || username.len() > 24 {
        return Err(AppError::bad_request(
            "INVALID_USERNAME",
            "Korisničko ime mora imati između 1 i 24 karaktera.",
        ));
    }
    let color = req.color.trim().to_string();
    if color.is_empty() || color.len() > 24 {
        return Err(AppError::bad_request(
            "INVALID_COLOR",
            "Izaberi validnu boju igrača.",
        ));
    }

    let existing = list_players(conn).await?;
    if existing.len() >= 4 {
        return Err(AppError::conflict(
            "LOBBY_FULL",
            "Lobi je pun (maksimalno 4 igrača).",
            None,
        ));
    }
    if existing
        .iter()
        .any(|p| p.username.eq_ignore_ascii_case(&username))
    {
        return Err(AppError::conflict(
            "USERNAME_TAKEN",
            format!("Ime '{username}' je već zauzeto u lobiju."),
            None,
        ));
    }

    let used_slots: HashSet<String> = existing.iter().map(|p| p.slot.clone()).collect();
    let slot = SLOTS
        .iter()
        .find(|s| !used_slots.contains(**s))
        .ok_or_else(|| AppError::conflict("LOBBY_FULL", "Nema slobodnih slotova.", None))?
        .to_string();

    let id = Uuid::new_v4().to_string();
    let session_token = Uuid::new_v4().to_string();

    let pkey = player_key(&id);
    redis::cmd("HSET")
        .arg(&pkey)
        .arg("username")
        .arg(&username)
        .arg("color")
        .arg(&color)
        .arg("slot")
        .arg(&slot)
        .arg("ready")
        .arg("false")
        .arg("session_token")
        .arg(&session_token)
        .query_async::<()>(conn)
        .await?;
    conn.expire::<_, ()>(&pkey, PLAYER_TTL_SEC).await?;
    conn.sadd::<_, _, ()>("lobby:players", &id).await?;
    conn.set_ex::<_, _, ()>(session_key(&session_token), &id, PLAYER_TTL_SEC as u64)
        .await?;

    let player = PlayerProfile {
        id,
        username,
        color,
        slot,
        ready: false,
    };

    Ok(JoinLobbyResponse {
        player,
        session_token,
    })
}

pub fn extract_session_token(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if let Some(token) = auth
            .strip_prefix("Bearer ")
            .or_else(|| auth.strip_prefix("bearer "))
        {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    if let Some(token) = headers.get("x-session-token").and_then(|v| v.to_str().ok()) {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub async fn authenticate_player(
    headers: &HeaderMap,
    conn: &mut MultiplexedConnection,
) -> Result<PlayerProfile, AppError> {
    let token = extract_session_token(headers)
        .ok_or_else(|| AppError::Unauthorized("Nedostaje session token.".to_string()))?;

    let player_id: Option<String> = conn.get(session_key(&token)).await?;
    let player_id = player_id
        .ok_or_else(|| AppError::Unauthorized("Sesija je istekla ili ne postoji.".to_string()))?;

    let map: HashMap<String, String> = conn.hgetall(player_key(&player_id)).await?;
    let stored_token = map.get("session_token").cloned().unwrap_or_default();
    if stored_token != token {
        return Err(AppError::Unauthorized(
            "Nevažeći session token.".to_string(),
        ));
    }

    conn.expire::<_, ()>(player_key(&player_id), PLAYER_TTL_SEC)
        .await?;
    conn.expire::<_, ()>(session_key(&token), PLAYER_TTL_SEC)
        .await?;

    parse_player(player_id, &map)
        .ok_or_else(|| AppError::Unauthorized("Profil igrača nije pronađen.".to_string()))
}

pub async fn update_player(
    conn: &mut MultiplexedConnection,
    target_id: &str,
    auth_player: &PlayerProfile,
    req: UpdatePlayerRequest,
) -> Result<PlayerProfile, AppError> {
    if auth_player.id != target_id {
        return Err(AppError::Unauthorized(
            "Možeš menjati samo sopstveni profil.".to_string(),
        ));
    }

    let match_state = get_match_state(conn).await?;
    if match_state.status != "lobby" {
        return Err(AppError::conflict(
            "MATCH_ALREADY_STARTED",
            "Profil se ne može menjati dok je meč aktivan.",
            None,
        ));
    }

    let pkey = player_key(target_id);
    if let Some(new_name) = req.username {
        let trimmed = new_name.trim().to_string();
        if trimmed.is_empty() || trimmed.len() > 24 {
            return Err(AppError::bad_request(
                "INVALID_USERNAME",
                "Korisničko ime mora imati između 1 i 24 karaktera.",
            ));
        }
        let others = list_players(conn).await?;
        if others
            .iter()
            .any(|p| p.id != target_id && p.username.eq_ignore_ascii_case(&trimmed))
        {
            return Err(AppError::conflict(
                "USERNAME_TAKEN",
                format!("Ime '{trimmed}' je već zauzeto."),
                None,
            ));
        }
        conn.hset::<_, _, _, ()>(&pkey, "username", trimmed).await?;
    }

    if let Some(new_color) = req.color {
        let trimmed = new_color.trim().to_string();
        if trimmed.is_empty() || trimmed.len() > 24 {
            return Err(AppError::bad_request(
                "INVALID_COLOR",
                "Izaberi validnu boju.",
            ));
        }
        conn.hset::<_, _, _, ()>(&pkey, "color", trimmed).await?;
    }

    if let Some(ready) = req.ready {
        conn.hset::<_, _, _, ()>(&pkey, "ready", if ready { "true" } else { "false" })
            .await?;
    }

    get_player(conn, target_id).await
}

pub async fn delete_player(
    conn: &mut MultiplexedConnection,
    target_id: &str,
    auth_player: &PlayerProfile,
) -> Result<(), AppError> {
    if auth_player.id != target_id {
        return Err(AppError::Unauthorized(
            "Možeš obrisati samo sopstvenu sesiju.".to_string(),
        ));
    }

    let match_state = get_match_state(conn).await?;
    if match_state.status == "running" {
        return Err(AppError::conflict(
            "MATCH_ALREADY_STARTED",
            "Ne možeš napustiti lobi dok partija traje (resetuj meč prvo).",
            None,
        ));
    }

    let map: HashMap<String, String> = conn.hgetall(player_key(target_id)).await?;
    if let Some(token) = map.get("session_token") {
        let _: () = conn.del(session_key(token)).await?;
    }
    let _: () = conn.del(player_key(target_id)).await?;
    let _: () = conn.srem("lobby:players", target_id).await?;
    Ok(())
}

pub async fn clear_all_players(conn: &mut MultiplexedConnection) -> Result<(), AppError> {
    for pattern in ["player:*", "session:*"] {
        let keys: Vec<String> = redis::cmd("KEYS").arg(pattern).query_async(conn).await?;
        if !keys.is_empty() {
            let _: () = conn.del(keys).await?;
        }
    }
    let _: () = conn.del("lobby:players").await?;
    Ok(())
}

pub async fn list_presets(conn: &mut MultiplexedConnection) -> Result<Vec<GamePreset>, AppError> {
    let ids: Vec<String> = conn.smembers("presets").await?;
    let mut presets = Vec::new();
    for id in ids {
        let map: HashMap<String, String> = conn.hgetall(preset_key(&id)).await?;
        if let Some(preset) = parse_preset(id, map) {
            presets.push(preset);
        }
    }
    presets.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(presets)
}

pub async fn get_preset(
    conn: &mut MultiplexedConnection,
    id: &str,
) -> Result<GamePreset, AppError> {
    let map: HashMap<String, String> = conn.hgetall(preset_key(id)).await?;
    parse_preset(id.to_string(), map)
        .ok_or_else(|| AppError::NotFound(format!("Preset '{id}' nije pronađen.")))
}

pub async fn create_preset(
    conn: &mut MultiplexedConnection,
    req: UpsertPresetRequest,
) -> Result<GamePreset, AppError> {
    validate_preset_req(&req)?;
    let preset = GamePreset {
        id: Uuid::new_v4().to_string(),
        name: req.name.trim().to_string(),
        shield_city_sec: req.shield_city_sec,
        shield_field_sec: req.shield_field_sec,
        supply_tick_sec: req.supply_tick_sec,
        match_duration_sec: req.match_duration_sec,
        starting_troops: req.starting_troops,
    };
    save_preset(conn, &preset).await?;
    Ok(preset)
}

pub async fn update_preset(
    conn: &mut MultiplexedConnection,
    id: &str,
    req: UpsertPresetRequest,
) -> Result<GamePreset, AppError> {
    validate_preset_req(&req)?;
    let exists: bool = conn.sismember("presets", id).await?;
    if !exists {
        return Err(AppError::NotFound(format!("Preset '{id}' nije pronađen.")));
    }
    let preset = GamePreset {
        id: id.to_string(),
        name: req.name.trim().to_string(),
        shield_city_sec: req.shield_city_sec,
        shield_field_sec: req.shield_field_sec,
        supply_tick_sec: req.supply_tick_sec,
        match_duration_sec: req.match_duration_sec,
        starting_troops: req.starting_troops,
    };
    save_preset(conn, &preset).await?;
    Ok(preset)
}

pub async fn delete_preset(conn: &mut MultiplexedConnection, id: &str) -> Result<(), AppError> {
    let count: usize = conn.scard("presets").await?;
    if count <= 1 {
        return Err(AppError::bad_request(
            "CANNOT_DELETE_LAST_PRESET",
            "Mora postojati bar jedan preset pravila.",
        ));
    }
    let exists: bool = conn.sismember("presets", id).await?;
    if !exists {
        return Err(AppError::NotFound(format!("Preset '{id}' nije pronađen.")));
    }

    let _: () = conn.srem("presets", id).await?;
    let _: () = conn.del(preset_key(id)).await?;

    let match_state = get_match_state(conn).await?;
    if match_state.active_preset_id == id {
        let remaining: Vec<String> = conn.smembers("presets").await?;
        if let Some(fallback) = remaining.into_iter().next() {
            conn.hset::<_, _, _, ()>("match:state", "active_preset_id", fallback)
                .await?;
        }
    }

    Ok(())
}

pub async fn set_active_preset(
    conn: &mut MultiplexedConnection,
    preset_id: &str,
) -> Result<MatchStateDto, AppError> {
    let match_state = get_match_state(conn).await?;
    if match_state.status != "lobby" {
        return Err(AppError::conflict(
            "MATCH_ALREADY_STARTED",
            "Preset se može menjati samo dok je meč u lobiju.",
            None,
        ));
    }
    let exists: bool = conn.sismember("presets", preset_id).await?;
    if !exists {
        return Err(AppError::NotFound(format!(
            "Preset '{preset_id}' nije pronađen."
        )));
    }
    conn.hset::<_, _, _, ()>("match:state", "active_preset_id", preset_id)
        .await?;
    get_match_state(conn).await
}

pub async fn get_lobby_state(
    conn: &mut MultiplexedConnection,
) -> Result<LobbyStateResponse, AppError> {
    let match_state = get_match_state(conn).await?;
    let players = list_players(conn).await?;
    let presets = list_presets(conn).await?;
    Ok(LobbyStateResponse {
        match_state,
        players,
        presets,
    })
}
