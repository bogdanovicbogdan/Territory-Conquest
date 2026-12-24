use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use redis::aio::MultiplexedConnection;
use tokio::sync::broadcast;

use crate::{
    error::AppError,
    models::events::{EventEnvelope, GameEvent},
};

pub const GAME_EVENTS_CHANNEL: &str = "game:events";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub async fn publish_event(
    conn: &mut MultiplexedConnection,
    event: GameEvent,
) -> Result<(), AppError> {
    let envelope = EventEnvelope {
        timestamp_ms: now_ms(),
        event,
    };
    let payload = serde_json::to_string(&envelope)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Failed to serialize event: {e}")))?;

    redis::cmd("PUBLISH")
        .arg(GAME_EVENTS_CHANNEL)
        .arg(payload)
        .query_async::<()>(conn)
        .await?;

    Ok(())
}

pub fn start_pubsub_listener(redis_client: redis::Client, events_tx: broadcast::Sender<String>) {
    tokio::spawn(async move {
        loop {
            match redis_client.get_async_pubsub().await {
                Ok(pubsub) => {
                    let (mut sink, mut stream) = pubsub.split();
                    if let Err(err) = sink.subscribe(GAME_EVENTS_CHANNEL).await {
                        tracing::error!(error = ?err, "Failed to subscribe to Redis Pub/Sub");
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        continue;
                    }
                    tracing::info!("Subscribed to Redis Pub/Sub channel '{GAME_EVENTS_CHANNEL}'");
                    while let Some(msg) = stream.next().await {
                        if let Ok(payload) = msg.get_payload::<String>() {
                            let _ = events_tx.send(payload);
                        }
                    }
                    tracing::warn!("Redis Pub/Sub stream ended; reconnecting...");
                }
                Err(err) => {
                    tracing::error!(error = ?err, "Redis Pub/Sub connection error; retrying...");
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
}
