use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};

use crate::{
    error::AppError,
    models::{
        events::GameEvent,
        lobby::{
            GamePreset, JoinLobbyRequest, JoinLobbyResponse, LobbyStateResponse, MatchStateDto,
            PlayerProfile, SetActivePresetRequest, UpdatePlayerRequest, UpsertPresetRequest,
        },
    },
    redis::{lobby_repo, pubsub},
    services::match_service,
    state::AppState,
};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/lobby/state", get(get_lobby_state))
        .route("/api/lobby/players", post(join_lobby))
        .route(
            "/api/lobby/players/{id}",
            get(get_player).put(update_player).delete(delete_player),
        )
        .route("/api/lobby/presets", get(list_presets).post(create_preset))
        .route(
            "/api/lobby/presets/{id}",
            axum::routing::put(update_preset).delete(delete_preset),
        )
        .route("/api/lobby/active-preset", post(set_active_preset))
        .route("/api/lobby/start", post(start_match))
        .route("/api/lobby/reset", post(reset_match))
}

async fn get_lobby_state(
    State(state): State<Arc<AppState>>,
) -> Result<Json<LobbyStateResponse>, AppError> {
    let mut conn = state.redis.clone();
    let res = lobby_repo::get_lobby_state(&mut conn).await?;
    Ok(Json(res))
}

async fn join_lobby(
    State(state): State<Arc<AppState>>,
    Json(req): Json<JoinLobbyRequest>,
) -> Result<(StatusCode, Json<JoinLobbyResponse>), AppError> {
    let mut conn = state.redis.clone();
    let res = lobby_repo::join_lobby(&mut conn, req).await?;
    let count = lobby_repo::list_players(&mut conn).await?.len();
    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::LobbyUpdated {
            action: format!(
                "{} se pridružio lobiju ({})",
                res.player.username, res.player.slot
            ),
            player_count: count,
        },
    )
    .await;
    Ok((StatusCode::CREATED, Json(res)))
}

async fn get_player(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<PlayerProfile>, AppError> {
    let mut conn = state.redis.clone();
    let player = lobby_repo::get_player(&mut conn, &id).await?;
    Ok(Json(player))
}

async fn update_player(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<UpdatePlayerRequest>,
) -> Result<Json<PlayerProfile>, AppError> {
    let mut conn = state.redis.clone();
    let auth = lobby_repo::authenticate_player(&headers, &mut conn).await?;
    let updated = lobby_repo::update_player(&mut conn, &id, &auth, req).await?;
    let count = lobby_repo::list_players(&mut conn).await?.len();
    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::LobbyUpdated {
            action: format!(
                "{} ažurirao profil (ready={})",
                updated.username, updated.ready
            ),
            player_count: count,
        },
    )
    .await;
    Ok(Json(updated))
}

async fn delete_player(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let mut conn = state.redis.clone();
    let auth = lobby_repo::authenticate_player(&headers, &mut conn).await?;
    lobby_repo::delete_player(&mut conn, &id, &auth).await?;
    let count = lobby_repo::list_players(&mut conn).await?.len();
    let _ = pubsub::publish_event(
        &mut conn,
        GameEvent::LobbyUpdated {
            action: format!("{} napustio lobi", auth.username),
            player_count: count,
        },
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_presets(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<GamePreset>>, AppError> {
    let mut conn = state.redis.clone();
    let presets = lobby_repo::list_presets(&mut conn).await?;
    Ok(Json(presets))
}

async fn create_preset(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpsertPresetRequest>,
) -> Result<(StatusCode, Json<GamePreset>), AppError> {
    let mut conn = state.redis.clone();
    let preset = lobby_repo::create_preset(&mut conn, req).await?;
    Ok((StatusCode::CREATED, Json(preset)))
}

async fn update_preset(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<UpsertPresetRequest>,
) -> Result<Json<GamePreset>, AppError> {
    let mut conn = state.redis.clone();
    let preset = lobby_repo::update_preset(&mut conn, &id, req).await?;
    Ok(Json(preset))
}

async fn delete_preset(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let mut conn = state.redis.clone();
    lobby_repo::delete_preset(&mut conn, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_active_preset(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SetActivePresetRequest>,
) -> Result<Json<MatchStateDto>, AppError> {
    let mut conn = state.redis.clone();
    let match_state = lobby_repo::set_active_preset(&mut conn, &req.preset_id).await?;
    Ok(Json(match_state))
}

async fn start_match(State(state): State<Arc<AppState>>) -> Result<Json<MatchStateDto>, AppError> {
    let match_state = match_service::start_match(&state).await?;
    Ok(Json(match_state))
}

async fn reset_match(State(state): State<Arc<AppState>>) -> Result<Json<MatchStateDto>, AppError> {
    let match_state = match_service::reset_match(&state).await?;
    Ok(Json(match_state))
}
