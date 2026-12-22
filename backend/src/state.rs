use neo4rs::Graph;
use tokio::sync::broadcast;

use crate::config::AppConfig;

#[derive(Clone)]
pub struct AppState {
    pub neo4j: Graph,
    pub redis_client: redis::Client,
    pub redis: redis::aio::MultiplexedConnection,
    pub events_tx: broadcast::Sender<String>,
    pub config: AppConfig,
}
