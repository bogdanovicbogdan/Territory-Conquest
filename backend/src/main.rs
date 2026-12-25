use std::{net::SocketAddr, sync::Arc};

use anyhow::Context;
use axum::{Json, Router, extract::State, routing::get};
use neo4rs::{ConfigBuilder, Graph, query};
use tokio::sync::broadcast;
use tower_http::cors::{Any, CorsLayer};
use tracing_subscriber::EnvFilter;

use territory_conquest::{
    config::AppConfig,
    error::AppError,
    models::HealthResponse,
    neo4j::seed,
    redis::{lobby_repo, pubsub},
    routes::{game_routes, lobby_routes, ws},
    services::supply_worker,
    state::AppState,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info")),
        )
        .init();

    let config = AppConfig::from_env();

    let neo4j_config = ConfigBuilder::default()
        .uri(&config.neo4j_uri)
        .user(&config.neo4j_user)
        .password(&config.neo4j_pass)
        .db("neo4j")
        .max_connections(16)
        .build()
        .context("Failed to build Neo4j configuration")?;

    let neo4j = Graph::connect(neo4j_config)
        .await
        .context("Failed to connect to Neo4j")?;

    seed::ensure_map_topology(&neo4j)
        .await
        .context("Failed to initialize map topology in Neo4j")?;

    let redis_client =
        redis::Client::open(config.redis_url.as_str()).context("Failed to create Redis client")?;
    let mut redis = redis_client
        .get_multiplexed_async_connection()
        .await
        .context("Failed to connect to Redis")?;

    lobby_repo::ensure_default_presets(&mut redis)
        .await
        .context("Failed to seed default presets in Redis")?;

    let (events_tx, _) = broadcast::channel::<String>(512);
    pubsub::start_pubsub_listener(redis_client.clone(), events_tx.clone());

    let state = Arc::new(AppState {
        neo4j,
        redis_client,
        redis,
        events_tx,
        config: config.clone(),
    });

    supply_worker::start_supply_worker(Arc::clone(&state));

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/health", get(health_handler))
        .merge(lobby_routes::router())
        .merge(game_routes::router())
        .merge(ws::router())
        .layer(cors)
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    tracing::info!("Server listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn health_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<HealthResponse>, AppError> {
    let mut neo_res = state
        .neo4j
        .execute(query("RETURN apoc.version() AS ver"))
        .await?;
    let apoc_version = match neo_res.next().await? {
        Some(row) => row.get::<String>("ver").unwrap_or_default(),
        None => String::new(),
    };

    let mut conn = state.redis.clone();
    let pong: String = redis::cmd("PING").query_async(&mut conn).await?;

    Ok(Json(HealthResponse {
        status: "ok".to_string(),
        neo4j: "connected".to_string(),
        apoc_version,
        redis: if pong == "PONG" {
            "connected".to_string()
        } else {
            pong
        },
    }))
}
