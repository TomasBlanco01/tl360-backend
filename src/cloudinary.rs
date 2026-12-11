//! Las imágenes subidas se guardan en Cloudinary; la base conserva solo la URL que devuelve.
//! Subida firmada con autenticación básica (clave:secreto), la que Cloudinary recomienda desde un
//! servidor: el secreto nunca llega al navegador.
use std::sync::Arc;
use std::time::Duration;

use reqwest::multipart::{Form, Part};

struct Config {
    url_subida: String,
    clave: String,
    secreto: String,
}

#[derive(Clone)]
pub struct Cloudinary {
    cliente: reqwest::Client,
    config: Option<Arc<Config>>,
}

/// Carpeta de la cuenta donde quedan las imágenes de la app.
const CARPETA: &str = "tl360";

impl Cloudinary {
    pub fn desactivado() -> Self {
        Self {
            cliente: cliente_http(),
            config: None,
        }
    }

    /// `url_subida` es `https://api.cloudinary.com/v1_1/<cloud_name>/image/upload` (otra en pruebas).
    pub fn con_url(url_subida: &str, clave: &str, secreto: &str) -> Self {
        Self {
            cliente: cliente_http(),
            config: Some(Arc::new(Config {
                url_subida: url_subida.into(),
                clave: clave.into(),
                secreto: secreto.into(),
            })),
        }
    }

    /// Lee `CLOUDINARY_CLOUD_NAME`, `CLOUDINARY_API_KEY` y `CLOUDINARY_API_SECRET`; si falta
    /// alguna, la subida de imágenes queda apagada.
    pub fn desde_entorno() -> Self {
        let leer = |v: &str| std::env::var(v).ok().filter(|s| !s.trim().is_empty());
        match (
            leer("CLOUDINARY_CLOUD_NAME"),
            leer("CLOUDINARY_API_KEY"),
            leer("CLOUDINARY_API_SECRET"),
        ) {
            (Some(nube), Some(clave), Some(secreto)) => Self::con_url(
                &format!(
                    "https://api.cloudinary.com/v1_1/{}/image/upload",
                    nube.trim()
                ),
                clave.trim(),
                secreto.trim(),
            ),
            _ => {
                tracing::warn!("Cloudinary sin configurar: la subida de imágenes queda apagada");
                Self::desactivado()
            }
        }
    }

    pub fn activo(&self) -> bool {
        self.config.is_some()
    }

    /// Sube la imagen y devuelve su URL pública (https).
    pub async fn subir(&self, datos: Vec<u8>, tipo: &str) -> Result<String, String> {
        let config = self.config.as_ref().ok_or("Cloudinary sin configurar")?;
        let archivo = Part::bytes(datos)
            .file_name("imagen")
            .mime_str(tipo)
            .map_err(|e| e.to_string())?;
        let form = Form::new().part("file", archivo).text("folder", CARPETA);
        let res = self
            .cliente
            .post(&config.url_subida)
            .basic_auth(&config.clave, Some(&config.secreto))
            .multipart(form)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let codigo = res.status();
        let cuerpo = res.bytes().await.map_err(|e| e.to_string())?;
        if !codigo.is_success() {
            return Err(format!(
                "cloudinary {codigo}: {}",
                String::from_utf8_lossy(&cuerpo)
            ));
        }
        let v: serde_json::Value = serde_json::from_slice(&cuerpo).map_err(|e| e.to_string())?;
        match v["secure_url"].as_str() {
            Some(url) if url.starts_with("https://") => Ok(url.to_string()),
            _ => Err(format!("cloudinary sin secure_url: {v}")),
        }
    }
}

fn cliente_http() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .expect("el cliente HTTP de Cloudinary no se pudo crear")
}
