pub mod events;
pub mod lobby;
pub mod map;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub neo4j: String,
    pub apoc_version: String,
    pub redis: String,
}
