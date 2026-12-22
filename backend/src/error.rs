use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<i64>,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{code}: {message}")]
    BadRequest { code: String, message: String },

    #[error("UNAUTHORIZED: {0}")]
    Unauthorized(String),

    #[error("NOT_FOUND: {0}")]
    NotFound(String),

    #[error("{code}: {message}")]
    Conflict {
        code: String,
        message: String,
        retry_after_ms: Option<i64>,
    },

    #[error("INTERNAL_ERROR: {0}")]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    pub fn bad_request(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::BadRequest {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn conflict(
        code: impl Into<String>,
        message: impl Into<String>,
        retry_after_ms: Option<i64>,
    ) -> Self {
        Self::Conflict {
            code: code.into(),
            message: message.into(),
            retry_after_ms,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            AppError::BadRequest { code, message } => (
                StatusCode::BAD_REQUEST,
                ErrorBody {
                    error: code,
                    message,
                    retry_after_ms: None,
                },
            ),
            AppError::Unauthorized(message) => (
                StatusCode::UNAUTHORIZED,
                ErrorBody {
                    error: "UNAUTHORIZED".to_string(),
                    message,
                    retry_after_ms: None,
                },
            ),
            AppError::NotFound(message) => (
                StatusCode::NOT_FOUND,
                ErrorBody {
                    error: "NOT_FOUND".to_string(),
                    message,
                    retry_after_ms: None,
                },
            ),
            AppError::Conflict {
                code,
                message,
                retry_after_ms,
            } => (
                StatusCode::CONFLICT,
                ErrorBody {
                    error: code,
                    message,
                    retry_after_ms,
                },
            ),
            AppError::Internal(err) => {
                tracing::error!(error = ?err, "Internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    ErrorBody {
                        error: "INTERNAL_ERROR".to_string(),
                        message: err.to_string(),
                        retry_after_ms: None,
                    },
                )
            }
        };

        (status, Json(body)).into_response()
    }
}

impl From<redis::RedisError> for AppError {
    fn from(err: redis::RedisError) -> Self {
        AppError::Internal(anyhow::anyhow!("Redis error: {err}"))
    }
}

impl From<neo4rs::Error> for AppError {
    fn from(err: neo4rs::Error) -> Self {
        AppError::Internal(anyhow::anyhow!("Neo4j error: {err}"))
    }
}

impl From<neo4rs::DeError> for AppError {
    fn from(err: neo4rs::DeError) -> Self {
        AppError::Internal(anyhow::anyhow!("Neo4j deserialization error: {err}"))
    }
}
