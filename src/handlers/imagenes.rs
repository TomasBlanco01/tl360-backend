//! Imágenes subidas desde la app (fotos del local, publicidades, difusiones). El front las achica y
//! las convierte a WebP; acá se controla el peso y que sea una imagen, y se guardan en Cloudinary.
//! La base guarda solo la URL que devuelve.
use std::time::Duration;

use axum::{body::Bytes, extract::State, http::StatusCode, Json};
use serde_json::{json, Value};

use crate::auth_extractor::CurrentUser;
use crate::errors::{AppError, AppResult};
use crate::rate_limit::espera_legible;
use crate::state::AppState;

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
    if !state.cloudinary.activo() {
        return Err(AppError::NoDisponible(
            "La subida de imágenes no está disponible en este momento".into(),
        ));
    }
    state.limiter.registrar(&clave);

    let url = state
        .cloudinary
        .subir(body.to_vec(), tipo)
        .await
        .map_err(|e| {
            tracing::error!("subida de imagen: {e}");
            AppError::NoDisponible("No se pudo guardar la imagen. Probá de nuevo".into())
        })?;
    Ok((StatusCode::CREATED, Json(json!({ "url": url }))))
}

#[cfg(test)]
mod tests {
    use super::tipo_por_firma;

    #[test]
    fn reconoce_las_imagenes_por_sus_primeros_bytes() {
        assert_eq!(tipo_por_firma(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(
            tipo_por_firma(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(tipo_por_firma(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(tipo_por_firma(b"<svg onload=alert(1)>"), None);
        assert_eq!(tipo_por_firma(b"RIFF"), None);
    }
}
