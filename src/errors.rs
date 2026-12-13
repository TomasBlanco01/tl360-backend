use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

/// Todas las respuestas de error se devuelven como `{"error": "..."}`, que es una de las dos
/// claves que ya sabe leer `tl360-frontend/src/lib/api.ts` (`body.message ?? body.error`).
#[derive(thiserror::Error, Debug)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),
    #[error("Token requerido")]
    Unauthorized,
    #[error("Token inválido o expirado")]
    InvalidToken,
    #[error("{0}")]
    AuthFailed(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    TooManyRequests(String),
    /// Un servicio externo (Cloudinary) no está configurado o falló.
    #[error("{0}")]
    NoDisponible(String),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Hash(#[from] bcrypt::BcryptError),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m.clone()),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, self.to_string()),
            AppError::InvalidToken => (StatusCode::UNAUTHORIZED, self.to_string()),
            AppError::AuthFailed(m) => (StatusCode::UNAUTHORIZED, m.clone()),
            AppError::Forbidden(m) => (StatusCode::FORBIDDEN, m.clone()),
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, m.clone()),
            AppError::Conflict(m) => (StatusCode::CONFLICT, m.clone()),
            AppError::TooManyRequests(m) => (StatusCode::TOO_MANY_REQUESTS, m.clone()),
            AppError::NoDisponible(m) => (StatusCode::SERVICE_UNAVAILABLE, m.clone()),
            // Datos que PostgreSQL no admite: un carácter nulo en un texto o una fecha fuera de su rango.
            AppError::Db(sqlx::Error::Database(d))
                if matches!(d.code().as_deref(), Some("22021" | "22008")) =>
            {
                (StatusCode::BAD_REQUEST, DATO_INVALIDO.to_string())
            }
            AppError::Db(e) => {
                tracing::error!("db error: {e}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Error interno".to_string(),
                )
            }
            AppError::Hash(e) => {
                tracing::error!("hash error: {e}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Error interno".to_string(),
                )
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// Mensaje único de los 403: habla de permisos, no de quién es dueño de qué.
const DATO_INVALIDO: &str = "Falta algún dato o tiene un formato inválido";

pub const SIN_PERMISOS: &str = "No tenés los permisos para realizar esta acción";

impl AppError {
    /// 403 genérico (recurso ajeno o acción reservada al superadmin).
    pub fn sin_permisos() -> Self {
        AppError::Forbidden(SIN_PERMISOS.into())
    }

    /// 403 de una regla de rol, con el motivo para que la persona sepa qué hacer.
    pub fn sin_permisos_por(motivo: &str) -> Self {
        AppError::Forbidden(format!("{SIN_PERMISOS}: {motivo}"))
    }
}

impl From<axum::extract::rejection::JsonRejection> for AppError {
    fn from(r: axum::extract::rejection::JsonRejection) -> Self {
        tracing::warn!("cuerpo inválido: {}", r.body_text());
        AppError::BadRequest(DATO_INVALIDO.into())
    }
}

/// Igual que `axum::Json` al leer el cuerpo, pero un JSON mal formado responde `{"error": ...}`
/// (que es lo que sabe leer el front) en vez de texto plano.
#[derive(axum::extract::FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub struct AppJson<T>(pub T);

/// Axum responde en texto y en inglés cuando la dirección no existe o un parámetro no se puede leer
/// (`/empresas/abc/turnos`): se pasa al mismo formato que el resto de los errores.
pub async fn errores_en_json(res: Response) -> Response {
    let status = res.status();
    let es_json = res
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes().starts_with(b"application/json"));
    if es_json || !(status.is_client_error() || status.is_server_error()) {
        return res;
    }
    let mensaje = match status {
        StatusCode::NOT_FOUND => "Esa dirección no existe",
        StatusCode::METHOD_NOT_ALLOWED => "Esa operación no está permitida",
        s if s.is_client_error() => DATO_INVALIDO,
        _ => "Error interno",
    };
    (status, Json(json!({ "error": mensaje }))).into_response()
}
