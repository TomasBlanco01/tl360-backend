//! Imágenes subidas desde la app (fotos del local, publicidades, difusiones). El front las achica y
//! las convierte a WebP antes de subirlas; acá solo se controla el peso y que sea una imagen.
use std::time::Duration;

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use serde_json::{json, Value};

use crate::auth_extractor::CurrentUser;
use crate::errors::{AppError, AppResult};
use crate::rate_limit::espera_legible;
use crate::state::AppState;

/// Igual que el CHECK de la tabla `imagen`.
pub const MAX_BYTES: usize = 256 * 1024;

/// El tipo se toma de los primeros bytes, no del encabezado que manda el cliente.
fn tipo_por_firma(b: &[u8]) -> Option<&'static str> {
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else {
        None
    }
}

pub async fn subir(
    user: CurrentUser,
    State(state): State<AppState>,
    body: Bytes,
) -> AppResult<(StatusCode, Json<Value>)> {
    let clave = format!("imagen:{}", user.id);
    if let Some(espera) = state
        .limiter
        .bloqueado(&clave, 60, Duration::from_secs(3600))
    {
        return Err(AppError::TooManyRequests(format!(
            "Subiste muchas imágenes seguidas. Probá de nuevo en {}",
            espera_legible(espera)
        )));
    }
    if body.is_empty() || body.len() > MAX_BYTES {
        return Err(AppError::BadRequest(
            "La imagen tiene que pesar menos de 256 KB".into(),
        ));
    }
    let tipo = tipo_por_firma(&body).ok_or_else(|| {
        AppError::BadRequest("Formato no soportado: subí una imagen WebP, JPEG o PNG".into())
    })?;
    state.limiter.registrar(&clave);

    // shortcut: las imágenes que se suben y no se usan (o se quitan después) quedan en la tabla; si
    // ocupan demasiado, borrar las que no aparezcan en foto_empresa, publicidad ni difusion.
    let id = sqlx::query_scalar::<_, i32>(
        "INSERT INTO imagen (usuario_id, tipo, datos) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(user.id)
    .bind(tipo)
    .bind(body.as_ref())
    .fetch_one(&state.db)
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn ver(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> AppResult<impl IntoResponse> {
    let (tipo, datos) = sqlx::query_as::<_, (String, Vec<u8>)>(
        "SELECT tipo::text, datos FROM imagen WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound("Imagen no encontrada".into()))?;
    Ok((
        [
            (header::CONTENT_TYPE, tipo),
            // Una imagen subida nunca cambia (cambiarla es subir otra): el navegador la guarda un año.
            (
                header::CACHE_CONTROL,
                "public, max-age=31536000, immutable".to_string(),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        datos,
    ))
}

#[cfg(test)]
mod tests {
    use super::tipo_por_firma;

    #[test]
    fn reconoce_las_imagenes_por_sus_primeros_bytes() {
        assert_eq!(tipo_por_firma(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(tipo_por_firma(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(tipo_por_firma(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(tipo_por_firma(b"<svg onload=alert(1)>"), None);
        assert_eq!(tipo_por_firma(b"RIFF"), None);
    }
}
