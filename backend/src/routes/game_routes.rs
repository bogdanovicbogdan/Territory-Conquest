use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use redis::AsyncCommands;
use serde::Deserialize;

use crate::{
    error::AppError,
    models::{
        events::GameEvent,
        map::{
            AttackAcceptedResponse, AttackRequest, BuildRequest, BuildResponse, DemolishRequest,
            DemolishResponse, GameMapSnapshot, LeaderboardResponse, MarchAcceptedResponse,
            MarchRequest, RoutePreview,
        },
    },
    neo4j::{algo_repo, map_repo},
    redis::{game_state, lobby_repo, pubsub},
    services::combat_service,
    state::AppState,
};

#[derive(Debug, Deserialize)]
struct ShortestPathQuery {
    from: String,
    to: String,
    mode: Option<String>,
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/game/map", get(get_map))
        .route("/api/game/build", post(build_handler))
        .route("/api/game/demolish", post(demolish_handler))
        .route("/api/game/attack", post(attack_handler))
        .route("/api/game/march", post(march_handler))
        .route("/api/game/shortest-path", get(shortest_path_handler))
        .route("/api/game/leaderboard", get(leaderboard_handler))
}

async fn get_map(State(state): State<Arc<AppState>>) -> Result<Json<GameMapSnapshot>, AppError> {
    let mut conn = state.redis.clone();
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    let snapshot = map_repo::get_map_snapshot(&state.neo4j, &mut conn, match_state).await?;
    Ok(Json(snapshot))
}

async fn build_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<BuildRequest>,
) -> Result<Json<BuildResponse>, AppError> {
    let mut conn = state.redis.clone();
    let player = lobby_repo::authenticate_player(&headers, &mut conn).await?;
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "running" {
        return Err(AppError::conflict(
            "MATCH_NOT_RUNNING",
            "Gradnja je moguća samo dok je partija u toku.",
            None,
        ));
    }

    let lock_pttl: i64 = conn.pttl(format!("lock:field:{}", req.field_id)).await?;
    if lock_pttl > 0 {
        return Err(AppError::conflict(
            "BATTLE_IN_PROGRESS",
            "Ne možete da gradite dok je polje pod napadom.",
            Some(lock_pttl),
        ));
    }

    let res = map_repo::build_building(&state.neo4j, &player.id, &req.field_id, &req.kind).await?;
    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::BuildingConstructed {
            field_id: res.field_id.clone(),
            player_id: player.id.clone(),
            player_name: player.username.clone(),
            kind: res.building.kind.clone(),
            remaining_troops: res.remaining_troops,
        },
    )
    .await;
    Ok(Json(res))
}

async fn demolish_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<DemolishRequest>,
) -> Result<Json<DemolishResponse>, AppError> {
    let mut conn = state.redis.clone();
    let player = lobby_repo::authenticate_player(&headers, &mut conn).await?;
    let match_state = lobby_repo::get_match_state(&mut conn).await?;
    if match_state.status != "running" {
        return Err(AppError::conflict(
            "MATCH_NOT_RUNNING",
            "Rušenje je moguće samo dok je partija u toku.",
            None,
        ));
    }

    let lock_pttl: i64 = conn.pttl(format!("lock:field:{}", req.field_id)).await?;
    if lock_pttl > 0 {
        return Err(AppError::conflict(
            "BATTLE_IN_PROGRESS",
            "Ne možete da rušite objekat dok je polje pod napadom.",
            Some(lock_pttl),
        ));
    }

    let res = map_repo::demolish_building(&state.neo4j, &player.id, &req.field_id).await?;
    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::BuildingDemolished {
            field_id: res.field_id.clone(),
            player_id: player.id.clone(),
            player_name: player.username.clone(),
            kind: res.removed_kind.clone(),
            troops: res.troops,
        },
    )
    .await;
    Ok(Json(res))
}

async fn attack_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<AttackRequest>,
) -> Result<(StatusCode, Json<AttackAcceptedResponse>), AppError> {
    let mut conn = state.redis.clone();
    let player = lobby_repo::authenticate_player(&headers, &mut conn).await?;
    let res = combat_service::launch_attack(state, player, req).await?;
    Ok((StatusCode::ACCEPTED, Json(res)))
}

async fn leaderboard_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<LeaderboardResponse>, AppError> {
    let mut conn = state.redis.clone();
    let lb = game_state::get_leaderboards(&mut conn, &state.neo4j).await?;
    Ok(Json(lb))
}

async fn march_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<MarchRequest>,
) -> Result<(StatusCode, Json<MarchAcceptedResponse>), AppError> {
    let mut conn = state.redis.clone();
    let player = lobby_repo::authenticate_player(&headers, &mut conn).await?;
    let res = combat_service::launch_march(state, player, req).await?;
    Ok((StatusCode::ACCEPTED, Json(res)))
}

async fn shortest_path_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<ShortestPathQuery>,
) -> Result<Json<RoutePreview>, AppError> {
    let mut conn = state.redis.clone();
    let player = lobby_repo::authenticate_player(&headers, &mut conn).await?;
    let mode = q.mode.unwrap_or_else(|| "transport".to_string());

    let path_res = match mode.as_str() {
        "attack" => {
            algo_repo::find_tactical_attack_path(&state.neo4j, &player.id, &q.from, &q.to).await?
        }
        _ => algo_repo::find_transport_path(&state.neo4j, &player.id, &q.from, &q.to).await?,
    };

    let preview = match path_res {
        Some((field_ids, total_cost)) => {
            let estimated_duration_ms = if mode == "attack" {
                0
            } else {
                ((total_cost * 800.0).round() as u64).clamp(1500, 6000)
            };
            RoutePreview {
                mode,
                from_id: q.from,
                to_id: q.to,
                field_ids,
                total_cost,
                estimated_duration_ms,
                reachable: true,
            }
        }
        None => RoutePreview {
            mode,
            from_id: q.from,
            to_id: q.to,
            field_ids: Vec::new(),
            total_cost: 0.0,
            estimated_duration_ms: 0,
            reachable: false,
        },
    };

    Ok(Json(preview))
}
