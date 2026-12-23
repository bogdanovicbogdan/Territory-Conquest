use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::HeaderMap,
    routing::{get, post},
};
use redis::AsyncCommands;

use crate::{
    error::AppError,
    models::map::{
        BuildRequest, BuildResponse, DemolishRequest, DemolishResponse, GameMapSnapshot,
    },
    neo4j::map_repo,
    redis::lobby_repo,
    state::AppState,
};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/game/map", get(get_map))
        .route("/api/game/build", post(build_handler))
        .route("/api/game/demolish", post(demolish_handler))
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
    Ok(Json(res))
}
