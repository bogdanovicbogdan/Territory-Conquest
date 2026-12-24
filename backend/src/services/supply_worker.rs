use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use neo4rs::query;
use redis::AsyncCommands;

use crate::{
    error::AppError,
    models::events::GameEvent,
    neo4j::{algo_repo, seed},
    redis::{game_state, lobby_repo, pubsub},
    services::match_service,
    state::AppState,
};

pub fn start_supply_worker(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            if let Err(err) = tick_step(&state).await {
                tracing::error!(error = ?err, "Supply worker tick error");
            }
        }
    });
}

async fn tick_step(state: &Arc<AppState>) -> Result<(), AppError> {
    let mut conn = state.redis.clone();
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "running" {
        return Ok(());
    }

    let match_ttl: i64 = conn.ttl("match:timer").await?;
    if match_ttl <= 0 {
        resolve_time_expired_victory(state).await?;
        return Ok(());
    }

    let supply_ttl: i64 = conn.ttl("supply:next_tick").await?;
    if supply_ttl <= 0 {
        let preset = lobby_repo::get_preset(&mut conn, &match_state.active_preset_id).await?;
        conn.set_ex::<_, _, ()>("supply:next_tick", "1", preset.supply_tick_sec)
            .await?;
        run_supply_tick(state).await?;
    }

    Ok(())
}

async fn run_supply_tick(state: &Arc<AppState>) -> Result<(), AppError> {
    let mut conn = state.redis.clone();
    let tick_number: u64 = conn.incr("supply:tick_count", 1_u64).await?;

    let players = lobby_repo::list_players(&mut conn).await?;
    let mut troop_updates: Vec<(String, i64)> = Vec::new();
    let mut isolated_count = 0_usize;

    for p in &players {
        let nodes = algo_repo::get_player_supply_nodes(&state.neo4j, &p.id).await?;
        let connected_ids: HashSet<String> = nodes
            .iter()
            .filter(|n| n.is_connected)
            .map(|n| n.field_id.clone())
            .collect();

        let region_bonus =
            algo_repo::get_player_completed_regions_bonus(&state.neo4j, &p.id, &connected_ids)
                .await?;
        let mut region_bonus_applied = false;

        for node in nodes {
            if node.is_connected {
                game_state::clear_field_isolation(&mut conn, &node.field_id).await?;
                let mut gain = 0_i64;
                if node.is_capital {
                    gain += 3;
                    if !region_bonus_applied && region_bonus > 0 {
                        gain += region_bonus;
                        region_bonus_applied = true;
                    }
                } else if node.is_city {
                    gain += 2;
                } else if node.has_factory {
                    gain += 2;
                }

                if gain > 0 {
                    troop_updates.push((node.field_id, gain));
                }
            } else {
                isolated_count += 1;
                let grace_active =
                    game_state::mark_field_isolated_if_new(&mut conn, &node.field_id).await?;
                if grace_active && (node.is_city || node.has_factory) {
                    troop_updates.push((node.field_id, 1));
                }
            }
        }
    }

    let updates_count = troop_updates.len();
    if !troop_updates.is_empty() {
        let payload: Vec<HashMap<&'static str, neo4rs::BoltType>> = troop_updates
            .into_iter()
            .map(|(id, delta)| {
                let mut m = HashMap::new();
                m.insert("id", id.into());
                m.insert("delta", delta.into());
                m
            })
            .collect();

        state
            .neo4j
            .run(
                query(
                    "UNWIND $updates AS u \
                     MATCH (f:Field {id: u.id}) \
                     SET f.troops = f.troops + u.delta",
                )
                .param("updates", payload),
            )
            .await?;

        seed::sync_all_edge_weights(&state.neo4j).await?;
    }

    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::SupplyTickProcessed {
            tick_number,
            updates_count,
            isolated_fields: isolated_count,
        },
    )
    .await;

    Ok(())
}

async fn resolve_time_expired_victory(state: &Arc<AppState>) -> Result<(), AppError> {
    let mut res = state
        .neo4j
        .execute(query(
            "MATCH (p:Player) \
             OPTIONAL MATCH (p)-[:CONTROLS]->(cap:Field:Capital) \
             OPTIONAL MATCH (p)-[:CONTROLS]->(f:Field) \
             RETURN p.id AS id, p.username AS username, \
                    count(DISTINCT cap) AS caps, count(DISTINCT f) AS fields \
             ORDER BY caps DESC, fields DESC",
        ))
        .await?;

    let mut winner_id: Option<String> = None;
    let mut winner_name: Option<String> = None;
    if let Some(row) = res.next().await? {
        winner_id = row.get("id").ok();
        winner_name = row.get("username").ok();
    }

    let mut conn = state.redis.clone();
    match_service::finalize_match(
        &mut conn,
        winner_id,
        winner_name,
        "Isteklo vreme partije".to_string(),
    )
    .await
}
