use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppError {
    NotFound,
    Unauthorized,
    Forbidden,
    InvalidData(String),
    Conflict(String),
    TooManyRequests,
    Db(String),
    Provider(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn status(&self) -> StatusCode {
        match self {
            AppError::NotFound => StatusCode::NOT_FOUND,
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::InvalidData(_) => StatusCode::BAD_REQUEST,
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            AppError::Db(_) => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::Provider(_) => StatusCode::BAD_GATEWAY,
        }
    }

    pub fn message(&self) -> String {
        match self {
            AppError::NotFound => "No encontramos lo que buscabas.".to_string(),
            AppError::Unauthorized => "Tu sesión expiró o no has iniciado sesión.".to_string(),
            AppError::Forbidden => "No tienes permiso para hacer esto.".to_string(),
            AppError::InvalidData(m) => m.clone(),
            AppError::Conflict(m) => m.clone(),
            AppError::TooManyRequests => {
                "Demasiados intentos. Espera un momento e intenta de nuevo.".to_string()
            }
            AppError::Db(m) => {
                eprintln!("[db] {m}");
                "No pudimos guardar o consultar la información. Intenta de nuevo.".to_string()
            }
            AppError::Provider(m) => {
                eprintln!("[provider] {m}");
                "El proveedor externo no respondió correctamente. Intenta de nuevo.".to_string()
            }
        }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message())
    }
}

impl std::error::Error for AppError {}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        (status, Json(serde_json::json!({ "error": self.message() }))).into_response()
    }
}

pub fn db_error(error: mongodb::error::Error) -> AppError {
    AppError::Db(error.to_string())
}
