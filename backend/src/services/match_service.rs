use std::time::{SystemTime, UNIX_EPOCH};

use redis::AsyncCommands;

use crate::{
    error::AppError, models::lobby::MatchStateDto, neo4j::seed, redis::lobby_repo, state::AppState,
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
        .del(vec!["match:timer", "supply:next_tick", "lb:match:fields"])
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

    for p in &players {
        let _: () = conn.zadd("lb:match:fields", &p.id, 3_i64).await?;
    }

    lobby_repo::get_match_state(&mut conn).await
}

pub async fn reset_match(state: &AppState) -> Result<MatchStateDto, AppError> {
    let mut conn = state.redis.clone();

    seed::clear_neo4j(&state.neo4j).await?;
    clear_match_redis_keys(&mut conn).await?;

    let players = lobby_repo::list_players(&mut conn).await?;
    for p in players {
        let _: () = conn
            .hset(format!("player:{}", p.id), "ready", "false")
            .await?;
    }

    let _: () = conn
        .hdel(
            "match:state",
            vec!["started_at", "winner_id", "winner_name", "win_reason"],
        )
        .await?;
    conn.hset::<_, _, _, ()>("match:state", "status", "lobby")
        .await?;

    lobby_repo::get_match_state(&mut conn).await
}
