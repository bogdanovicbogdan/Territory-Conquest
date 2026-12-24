use std::{collections::HashSet, sync::Arc, time::Duration};

use neo4rs::query;
use rand::Rng;
use redis::AsyncCommands;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        events::GameEvent,
        lobby::PlayerProfile,
        map::{AttackAcceptedResponse, AttackRequest, MarchAcceptedResponse, MarchRequest},
    },
    neo4j::{algo_repo, map_repo, seed::sync_field_edge_weights},
    redis::{game_state, lobby_repo, lua, pubsub},
    services::match_service,
    state::AppState,
};

pub async fn launch_attack(
    state: Arc<AppState>,
    player: PlayerProfile,
    req: AttackRequest,
) -> Result<AttackAcceptedResponse, AppError> {
    if req.troops < 1 {
        return Err(AppError::bad_request(
            "INVALID_TROOPS",
            "Broj poslatih trupa mora biti najmanje 1.",
        ));
    }
    if req.from_id == req.to_id {
        return Err(AppError::bad_request(
            "SAME_FIELD",
            "Polazno i ciljno polje ne mogu biti isto polje.",
        ));
    }

    let mut conn = state.redis.clone();
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "running" {
        return Err(AppError::conflict(
            "MATCH_NOT_RUNNING",
            "Napad je moguć samo dok je partija u toku.",
            None,
        ));
    }

    let mut adj_res = state
        .neo4j
        .execute(
            query(
                "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(from:Field {id: $fromId})-[:BORDERS]-(to:Field {id: $toId}) \
                 OPTIONAL MATCH (toOwner:Player)-[:CONTROLS]->(to) \
                 RETURN from.troops AS fromTroops, to.troops AS defTroops, toOwner.id AS toOwnerId",
            )
            .param("playerId", player.id.as_str())
            .param("fromId", req.from_id.as_str())
            .param("toId", req.to_id.as_str()),
        )
        .await?;

    let row = match adj_res.next().await? {
        Some(r) => r,
        None => {
            let mut diag = state
                .neo4j
                .execute(
                    query(
                        "OPTIONAL MATCH (from:Field {id: $fromId}) \
                         OPTIONAL MATCH (fromOwner:Player)-[:CONTROLS]->(from) \
                         OPTIONAL MATCH (to:Field {id: $toId}) \
                         RETURN from.id AS fId, fromOwner.id AS fOwner, to.id AS tId",
                    )
                    .param("fromId", req.from_id.as_str())
                    .param("toId", req.to_id.as_str()),
                )
                .await?;
            if let Some(d) = diag.next().await? {
                let f_id: Option<String> = d.get("fId").ok();
                let t_id: Option<String> = d.get("tId").ok();
                let f_owner: Option<String> = d.get("fOwner").ok();
                if f_id.is_none() || t_id.is_none() {
                    return Err(AppError::NotFound(
                        "Polazno ili ciljno polje ne postoji.".to_string(),
                    ));
                }
                if f_owner.as_deref() != Some(player.id.as_str()) {
                    return Err(AppError::bad_request(
                        "NOT_OWNER",
                        "Možeš napasti samo sa sopstvenog polja.",
                    ));
                }
            }
            return Err(AppError::bad_request(
                "NOT_ADJACENT",
                "Ciljno polje nije susedno izabranom polaznom polju.",
            ));
        }
    };

    let to_owner_id: Option<String> = row.get("toOwnerId").ok();
    if to_owner_id.as_deref() == Some(player.id.as_str()) {
        return Err(AppError::bad_request(
            "TARGET_IS_OWN_FIELD",
            "Ciljno polje je već pod tvojom kontrolom (koristi Transport trupa).",
        ));
    }

    let from_troops: i64 = row.get("fromTroops").unwrap_or(0);
    let def_troops: i64 = row.get("defTroops").unwrap_or(0);

    if from_troops < req.troops {
        let existing_lock: i64 = conn.pttl(format!("lock:field:{}", req.to_id)).await?;
        if existing_lock > 0 {
            return Err(AppError::conflict(
                "BATTLE_IN_PROGRESS",
                "Na ciljno polje se već vodi bitka!",
                Some(existing_lock),
            ));
        }
        return Err(AppError::bad_request(
            "INSUFFICIENT_TROOPS",
            format!(
                "Nedovoljno trupa na polju {} (ima {from_troops}, traženo {}).",
                req.from_id, req.troops
            ),
        ));
    }

    let duration_ms = ((2000 + (req.troops + def_troops) * 150).clamp(2000, 6000)) as u64;
    let battle_id = Uuid::new_v4().to_string();

    let lock_res =
        lua::acquire_battle_lock(&mut conn, &req.from_id, &req.to_id, &battle_id, duration_ms)
            .await?;

    if !lock_res.acquired {
        let msg = match lock_res.code.as_str() {
            "SHIELD_ACTIVE" => "Ciljno polje je pod privremenim TTL štitom!",
            "BATTLE_IN_PROGRESS" => "Ciljno polje je već zaključano aktivnom bitkom!",
            "SOURCE_UNDER_ATTACK" => {
                "Sa polja koje je trenutno pod napadom ne možeš pokrenuti napad!"
            }
            _ => "Napad je blokiran Redis lock-om.",
        };
        return Err(AppError::conflict(
            lock_res.code,
            msg,
            if lock_res.ttl_ms > 0 {
                Some(lock_res.ttl_ms)
            } else {
                None
            },
        ));
    }

    let mut deduct_res = state
        .neo4j
        .execute(
            query(
                "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(from:Field {id: $fromId}) \
                 WHERE from.troops >= $sentTroops \
                 SET from.troops = from.troops - $sentTroops \
                 RETURN from.troops AS remaining",
            )
            .param("playerId", player.id.as_str())
            .param("fromId", req.from_id.as_str())
            .param("sentTroops", req.troops),
        )
        .await?;

    if deduct_res.next().await?.is_none() {
        let _ = lua::release_battle_lock(&mut conn, &req.to_id, &battle_id).await;
        return Err(AppError::bad_request(
            "INSUFFICIENT_TROOPS",
            "Nedovoljno trupa za slanje (trupe su u međuvremenu poslate).",
        ));
    }

    let _ = sync_field_edge_weights(&state.neo4j, &req.from_id).await;

    if lock_res.broke_shield {
        let _ = pubsub::publish_event(
            &mut conn,
            GameEvent::ShieldBroken {
                field_id: req.from_id.clone(),
                player_id: player.id.clone(),
                player_name: player.username.clone(),
            },
        )
        .await;
    }

    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::BattleStarted {
            battle_id: battle_id.clone(),
            from_id: req.from_id.clone(),
            to_id: req.to_id.clone(),
            attacker_id: player.id.clone(),
            attacker_name: player.username.clone(),
            attacker_slot: player.slot.clone(),
            attacker_color: player.color.clone(),
            sent_troops: req.troops,
            duration_ms,
        },
    )
    .await;

    let state_bg = Arc::clone(&state);
    let attacker_bg = player.clone();
    let from_bg = req.from_id.clone();
    let to_bg = req.to_id.clone();
    let battle_bg = battle_id.clone();
    let sent_bg = req.troops;

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(duration_ms)).await;
        if let Err(err) = resolve_battle(
            state_bg.clone(),
            attacker_bg,
            from_bg,
            to_bg.clone(),
            battle_bg.clone(),
            sent_bg,
        )
        .await
        {
            tracing::error!(error = ?err, "Failed to resolve battle {battle_bg}");
            let mut c = state_bg.redis.clone();
            let _ = lua::release_battle_lock(&mut c, &to_bg, &battle_bg).await;
        }
    });

    Ok(AttackAcceptedResponse {
        battle_id,
        from_id: req.from_id,
        to_id: req.to_id,
        sent_troops: req.troops,
        duration_ms,
        broke_shield: lock_res.broke_shield,
    })
}

async fn resolve_battle(
    state: Arc<AppState>,
    attacker: PlayerProfile,
    from_id: String,
    to_id: String,
    battle_id: String,
    sent_troops: i64,
) -> Result<(), AppError> {
    let mut conn = state.redis.clone();

    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "running" {
        let _ = lua::release_battle_lock(&mut conn, &to_id, &battle_id).await;
        return Ok(());
    }

    let mut res = state
        .neo4j
        .execute(
            query(
                "MATCH (to:Field {id: $toId}) \
                 OPTIONAL MATCH (toOwner:Player)-[:CONTROLS]->(to) \
                 OPTIONAL MATCH (to)-[:HAS_BUILDING]->(b:Building) \
                 RETURN to.name AS name, to.troops AS troops, to.terrain AS terrain, \
                        labels(to) AS labels, b.kind AS bKind, \
                        toOwner.id AS ownerId, toOwner.username AS ownerName, toOwner.slot AS ownerSlot",
            )
            .param("toId", to_id.as_str()),
        )
        .await?;

    let Some(row) = res.next().await? else {
        let _ = lua::release_battle_lock(&mut conn, &to_id, &battle_id).await;
        return Ok(());
    };

    let to_name: String = row.get("name")?;
    let def_troops: i64 = row.get("troops").unwrap_or(0);
    let terrain: String = row.get("terrain")?;
    let labels: Vec<String> = row.get("labels").unwrap_or_default();
    let b_kind: Option<String> = row.get("bKind").ok();
    let prev_owner_id: Option<String> = row.get("ownerId").ok();
    let prev_owner_name: Option<String> = row.get("ownerName").ok();
    let prev_owner_slot: Option<String> = row.get("ownerSlot").ok();

    let is_city = labels.iter().any(|l| l == "City");
    let is_capital = labels.iter().any(|l| l == "Capital");

    let terrain_mult = match terrain.as_str() {
        "mountain" => 1.30,
        "forest" => 1.15,
        _ => 1.0,
    };
    let fort_bonus = if b_kind.as_deref() == Some("fort") {
        0.35
    } else {
        0.0
    };
    let def_mult = terrain_mult + fort_bonus;

    let (conquered, troops_left) = if def_troops <= 0 {
        (true, sent_troops)
    } else {
        let mut rng = rand::thread_rng();
        let rng_atk: f64 = rng.gen_range(0.85_f64..=1.15_f64);
        let rng_def: f64 = rng.gen_range(0.85_f64..=1.15_f64);

        let eff_atk = (sent_troops as f64) * rng_atk;
        let eff_def = (def_troops as f64) * def_mult * rng_def;

        if eff_atk > eff_def {
            let survivors = ((eff_atk - eff_def) / rng_atk).round().max(1.0) as i64;
            (true, survivors)
        } else {
            let def_survivors = ((eff_def - eff_atk * 0.8) / (def_mult * rng_def))
                .round()
                .max(1.0) as i64;
            (false, def_survivors)
        }
    };

    let mut shield_ttl_sec: Option<u64> = None;
    let (new_owner_id, new_owner_name, new_owner_slot);

    if conquered {
        let update_cypher = "\
            MATCH (p:Player {id: $playerId}), (to:Field {id: $toId}) \
            OPTIONAL MATCH (:Player)-[oldRel:CONTROLS]->(to) \
            DELETE oldRel \
            REMOVE to:Neutral:P1:P2:P3:P4 \
            FOREACH (_ IN CASE WHEN $slot = 'P1' THEN [1] ELSE [] END | SET to:P1) \
            FOREACH (_ IN CASE WHEN $slot = 'P2' THEN [1] ELSE [] END | SET to:P2) \
            FOREACH (_ IN CASE WHEN $slot = 'P3' THEN [1] ELSE [] END | SET to:P3) \
            FOREACH (_ IN CASE WHEN $slot = 'P4' THEN [1] ELSE [] END | SET to:P4) \
            CREATE (p)-[:CONTROLS {captured_at: timestamp()}]->(to) \
            SET to.troops = $troops";

        state
            .neo4j
            .run(
                query(update_cypher)
                    .param("playerId", attacker.id.as_str())
                    .param("toId", to_id.as_str())
                    .param("slot", attacker.slot.as_str())
                    .param("troops", troops_left),
            )
            .await?;

        sync_field_edge_weights(&state.neo4j, &to_id).await?;

        let preset = lobby_repo::get_preset(&mut conn, &match_state.active_preset_id).await?;
        let ttl_sec = if is_city || is_capital {
            preset.shield_city_sec
        } else {
            preset.shield_field_sec
        };
        game_state::set_field_shield(&mut conn, &to_id, ttl_sec).await?;
        shield_ttl_sec = Some(ttl_sec);

        game_state::clear_field_isolation(&mut conn, &to_id).await?;
        sync_all_players_isolation(&state).await?;

        let counts = count_fields_per_player(&state).await?;
        game_state::set_match_leaderboard_counts(&mut conn, &counts).await?;
        if is_capital {
            game_state::increment_global_capitals(&mut conn, &attacker.username).await?;
        }

        new_owner_id = Some(attacker.id.clone());
        new_owner_name = Some(attacker.username.clone());
        new_owner_slot = Some(attacker.slot.clone());
    } else {
        state
            .neo4j
            .run(
                query("MATCH (to:Field {id: $toId}) SET to.troops = $troops")
                    .param("toId", to_id.as_str())
                    .param("troops", troops_left),
            )
            .await?;
        sync_field_edge_weights(&state.neo4j, &to_id).await?;

        new_owner_id = prev_owner_id;
        new_owner_name = prev_owner_name;
        new_owner_slot = prev_owner_slot;
    }

    let _ = lua::release_battle_lock(&mut conn, &to_id, &battle_id).await?;

    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::BattleResolved {
            battle_id,
            from_id,
            to_id,
            to_name,
            attacker_id: attacker.id,
            attacker_name: attacker.username,
            conquered,
            new_owner_id,
            new_owner_name,
            new_owner_slot,
            troops_left,
            shield_ttl_sec,
            is_capital,
        },
    )
    .await;

    if conquered && is_capital {
        match_service::check_capital_victory(&state).await?;
    }

    Ok(())
}

async fn count_fields_per_player(state: &AppState) -> Result<Vec<(String, i64)>, AppError> {
    let mut res = state
        .neo4j
        .execute(query(
            "MATCH (p:Player) \
             OPTIONAL MATCH (p)-[:CONTROLS]->(f:Field) \
             RETURN p.id AS id, count(f) AS cnt",
        ))
        .await?;
    let mut counts = Vec::new();
    while let Some(row) = res.next().await? {
        let id: String = row.get("id")?;
        let cnt: i64 = row.get("cnt").unwrap_or(0);
        counts.push((id, cnt));
    }
    Ok(counts)
}

async fn sync_all_players_isolation(state: &AppState) -> Result<(), AppError> {
    let mut p_res = state
        .neo4j
        .execute(query("MATCH (p:Player) RETURN p.id AS id"))
        .await?;
    let mut player_ids = Vec::new();
    while let Some(row) = p_res.next().await? {
        player_ids.push(row.get::<String>("id")?);
    }

    let mut conn = state.redis.clone();
    for pid in player_ids {
        let connected = map_repo::get_connected_fields_for_player(&state.neo4j, &pid).await?;
        let mut owned_res = state
            .neo4j
            .execute(
                query("MATCH (:Player {id: $pid})-[:CONTROLS]->(f:Field) RETURN f.id AS fid")
                    .param("pid", pid.as_str()),
            )
            .await?;
        let mut owned_all = HashSet::new();
        while let Some(row) = owned_res.next().await? {
            owned_all.insert(row.get::<String>("fid")?);
        }
        game_state::sync_isolation_markers(&mut conn, &connected, &owned_all).await?;
    }
    Ok(())
}

pub async fn launch_march(
    state: Arc<AppState>,
    player: PlayerProfile,
    req: MarchRequest,
) -> Result<MarchAcceptedResponse, AppError> {
    if req.troops < 1 {
        return Err(AppError::bad_request(
            "INVALID_TROOPS",
            "Broj trupa za transport mora biti najmanje 1.",
        ));
    }
    if req.from_id == req.to_id {
        return Err(AppError::bad_request(
            "SAME_FIELD",
            "Polazno i odredišno polje ne mogu biti isto polje.",
        ));
    }

    let mut conn = state.redis.clone();
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "running" {
        return Err(AppError::conflict(
            "MATCH_NOT_RUNNING",
            "Transport trupa je moguć samo dok je partija u toku.",
            None,
        ));
    }

    let lock_pttl: i64 = conn.pttl(format!("lock:field:{}", req.from_id)).await?;
    if lock_pttl > 0 {
        return Err(AppError::conflict(
            "SOURCE_UNDER_ATTACK",
            "Ne možeš slati trupe sa polja koje je trenutno pod napadom.",
            Some(lock_pttl),
        ));
    }

    let path_res =
        algo_repo::find_transport_path(&state.neo4j, &player.id, &req.from_id, &req.to_id).await?;

    let Some((path, total_cost)) = path_res else {
        return Err(AppError::bad_request(
            "NO_CONTROLLED_PATH",
            "Ne postoji bezbedan put isključivo kroz tvoja polja između izabranih polja.",
        ));
    };

    let mut deduct_res = state
        .neo4j
        .execute(
            query(
                "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(from:Field {id: $fromId}) \
                 WHERE from.troops >= $troops \
                 SET from.troops = from.troops - $troops \
                 RETURN from.troops AS remaining",
            )
            .param("playerId", player.id.as_str())
            .param("fromId", req.from_id.as_str())
            .param("troops", req.troops),
        )
        .await?;

    if deduct_res.next().await?.is_none() {
        return Err(AppError::bad_request(
            "INSUFFICIENT_TROOPS",
            "Nedovoljno trupa na polaznom polju.",
        ));
    }
    let _ = sync_field_edge_weights(&state.neo4j, &req.from_id).await;

    let duration_ms = ((total_cost * 800.0).round() as u64).clamp(1500, 6000);
    let march_id = Uuid::new_v4().to_string();

    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::TroopsMarching {
            march_id: march_id.clone(),
            player_id: player.id.clone(),
            player_name: player.username.clone(),
            from_id: req.from_id.clone(),
            to_id: req.to_id.clone(),
            path: path.clone(),
            troops: req.troops,
            duration_ms,
        },
    )
    .await;

    let state_bg = Arc::clone(&state);
    let player_id_bg = player.id.clone();
    let from_bg = req.from_id.clone();
    let to_bg = req.to_id.clone();
    let path_bg = path.clone();
    let march_bg = march_id.clone();
    let troops_bg = req.troops;

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(duration_ms)).await;
        if let Err(err) = resolve_march(
            state_bg,
            player_id_bg,
            from_bg,
            to_bg,
            path_bg,
            march_bg,
            troops_bg,
        )
        .await
        {
            tracing::error!(error = ?err, "Failed to resolve troop march");
        }
    });

    Ok(MarchAcceptedResponse {
        march_id,
        from_id: req.from_id,
        to_id: req.to_id,
        path,
        total_cost,
        troops: req.troops,
        duration_ms,
    })
}

async fn resolve_march(
    state: Arc<AppState>,
    player_id: String,
    from_id: String,
    to_id: String,
    path: Vec<String>,
    march_id: String,
    troops: i64,
) -> Result<(), AppError> {
    let mut conn = state.redis.clone();
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "running" {
        return Ok(());
    }

    let mut owned_res = state
        .neo4j
        .execute(
            query(
                "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(f:Field) \
                 WHERE f.id IN $path \
                 RETURN f.id AS id",
            )
            .param("playerId", player_id.as_str())
            .param("path", path.clone()),
        )
        .await?;

    let mut owned_on_path = std::collections::HashSet::new();
    while let Some(row) = owned_res.next().await? {
        if let Ok(id) = row.get::<String>("id") {
            owned_on_path.insert(id);
        }
    }

    let landed_id = path
        .iter()
        .skip_while(|id| !owned_on_path.contains(*id))
        .take_while(|id| owned_on_path.contains(*id))
        .last()
        .cloned();

    if let Some(ref target_id) = landed_id {
        state
            .neo4j
            .run(
                query(
                    "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(f:Field {id: $fieldId}) \
                     SET f.troops = f.troops + $troops",
                )
                .param("playerId", player_id.as_str())
                .param("fieldId", target_id.as_str())
                .param("troops", troops),
            )
            .await?;
        let _ = sync_field_edge_weights(&state.neo4j, target_id).await;
    }

    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::TroopsArrived {
            march_id,
            player_id,
            from_id,
            to_id,
            landed_id,
            troops,
        },
    )
    .await;

    Ok(())
}
