use std::time::{SystemTime, UNIX_EPOCH};

use neo4rs::query;
use redis::AsyncCommands;

use crate::{
    error::AppError,
    models::{events::GameEvent, lobby::MatchStateDto},
    neo4j::seed,
    redis::{lobby_repo, pubsub},
    state::AppState,
};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

async fn clear_match_redis_keys(
    conn: &mut redis::aio::MultiplexedConnection,
) -> Result<(), AppError> {
    let patterns = [
        "lock:field:*",
        "shield:field:*",
        "isolated:seen:*",
        "grace:isolated:*",
    ];
    for pat in patterns {
        let keys: Vec<String> = redis::cmd("KEYS").arg(pat).query_async(conn).await?;
        if !keys.is_empty() {
            let _: () = conn.del(keys).await?;
        }
    }

    let _: () = conn
        .del(vec![
            "match:timer",
            "supply:next_tick",
            "supply:tick_count",
            "lb:match:fields",
        ])
        .await?;

    Ok(())
}

pub async fn start_match(state: &AppState) -> Result<MatchStateDto, AppError> {
    let mut conn = state.redis.clone();
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "lobby" {
        return Err(AppError::conflict(
            "MATCH_ALREADY_STARTED",
            "Meč je već pokrenut ili završen. Resetuj partiju prvo.",
            None,
        ));
    }

    let players = lobby_repo::list_players(&mut conn).await?;
    if players.len() < 2 {
        return Err(AppError::bad_request(
            "NOT_ENOUGH_PLAYERS",
            "Potrebna su najmanje 2 igrača u lobiju za početak meča.",
        ));
    }
    if !players.iter().all(|p| p.ready) {
        return Err(AppError::bad_request(
            "PLAYERS_NOT_READY",
            "Svi igrači u lobiju moraju biti spremni (Ready).",
        ));
    }

    let preset = lobby_repo::get_preset(&mut conn, &match_state.active_preset_id).await?;

    clear_match_redis_keys(&mut conn).await?;
    seed::seed_match(&state.neo4j, &players, &preset).await?;

    let started_at = now_ms();
    let _: () = conn
        .hdel(
            "match:state",
            vec!["winner_id", "winner_name", "win_reason"],
        )
        .await?;
    redis::cmd("HSET")
        .arg("match:state")
        .arg("status")
        .arg("running")
        .arg("started_at")
        .arg(started_at)
        .query_async::<()>(&mut conn)
        .await?;

    conn.set_ex::<_, _, ()>("match:timer", "1", preset.match_duration_sec)
        .await?;
    conn.set_ex::<_, _, ()>("supply:next_tick", "1", preset.supply_tick_sec)
        .await?;

    let mut count_res = state
        .neo4j
        .execute(query(
            "MATCH (p:Player) \
             OPTIONAL MATCH (p)-[:CONTROLS]->(f:Field) \
             RETURN p.id AS id, count(f) AS cnt",
        ))
        .await?;
    while let Some(row) = count_res.next().await? {
        let pid: String = row.get("id")?;
        let cnt: i64 = row.get("cnt").unwrap_or(0);
        let _: () = conn.zadd("lb:match:fields", pid, cnt).await?;
    }

    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::MatchStarted {
            preset_id: preset.id.clone(),
            match_duration_sec: preset.match_duration_sec,
            supply_tick_sec: preset.supply_tick_sec,
        },
    )
    .await;

    lobby_repo::get_match_state(&mut conn).await
}

pub async fn reset_match(state: &AppState) -> Result<MatchStateDto, AppError> {
    let mut conn = state.redis.clone();

    seed::reset_match_state(&state.neo4j).await?;
    clear_match_redis_keys(&mut conn).await?;

    lobby_repo::clear_all_players(&mut conn).await?;

    let _: () = conn
        .hdel(
            "match:state",
            vec!["started_at", "winner_id", "winner_name", "win_reason"],
        )
        .await?;
    conn.hset::<_, _, _, ()>("match:state", "status", "lobby")
        .await?;

    let _ = pubsub::publish_event(&mut conn, GameEvent::MatchReset).await;

    lobby_repo::get_match_state(&mut conn).await
}

pub async fn check_capital_victory(state: &AppState) -> Result<(), AppError> {
    let mut conn = state.redis.clone();
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "running" {
        return Ok(());
    }

    let mut res = state
        .neo4j
        .execute(query(
            "MATCH (cap:Field:Capital) \
             OPTIONAL MATCH (p:Player)-[:CONTROLS]->(cap) \
             RETURN cap.id AS capId, p.id AS ownerId, p.username AS ownerName",
        ))
        .await?;

    let mut owner_id: Option<String> = None;
    let mut owner_name: Option<String> = None;
    let mut cap_ids = Vec::new();

    while let Some(row) = res.next().await? {
        let cap_id: String = row.get("capId")?;
        let oid: Option<String> = row.get("ownerId").ok();
        let oname: Option<String> = row.get("ownerName").ok();
        cap_ids.push(cap_id);

        let Some(oid) = oid else {
            return Ok(());
        };
        match &owner_id {
            None => {
                owner_id = Some(oid);
                owner_name = oname;
            }
            Some(existing) if existing == &oid => {}
            Some(_) => return Ok(()),
        }
    }

    if cap_ids.is_empty() || owner_id.is_none() {
        return Ok(());
    }

    for cap_id in cap_ids {
        let locked: bool = conn.exists(format!("lock:field:{cap_id}")).await?;
        if locked {
            return Ok(());
        }
    }

    finalize_match(
        &mut conn,
        owner_id,
        owner_name,
        "Dominacija svih prestonica".to_string(),
    )
    .await
}

pub async fn finalize_match(
    conn: &mut redis::aio::MultiplexedConnection,
    winner_id: Option<String>,
    winner_name: Option<String>,
    reason: String,
) -> Result<(), AppError> {
    redis::cmd("HSET")
        .arg("match:state")
        .arg("status")
        .arg("finished")
        .arg("winner_id")
        .arg(winner_id.as_deref().unwrap_or(""))
        .arg("winner_name")
        .arg(winner_name.as_deref().unwrap_or(""))
        .arg("win_reason")
        .arg(&reason)
        .query_async::<()>(conn)
        .await?;

    lobby_repo::clear_all_players(conn).await?;

    let _ = pubsub::publish_event(
        conn,
        GameEvent::MatchEnded {
            winner_id,
            winner_name,
            reason,
        },
    )
    .await;

    Ok(())
}
