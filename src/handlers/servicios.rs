//! Servicios (cada uno con su duración y precio) y profesionales de un comercio. Como los horarios,
//! el dueño manda la lista completa y se reemplaza; cada lista se puede guardar por separado.
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};

use crate::auth_extractor::CurrentUser;
use crate::errors::{AppError, AppJson, AppResult};
use crate::handlers::empresas::{resolver_empresa_id, verificar_dueno};
use crate::state::AppState;

const MAX_ITEMS: usize = 50;

#[derive(Serialize, Deserialize, FromRow)]
pub struct Servicio {
    /// Ausente en los nuevos; los que ya existen conservan su id (los turnos tomados lo nombran).
    #[serde(default)]
    id: Option<i32>,
    nombre: String,
    duracion_min: i32,
    /// En pesos.
    precio: Option<i32>,
}

#[derive(Serialize, Deserialize, FromRow)]
pub struct Profesional {
    #[serde(default)]
    id: Option<i32>,
    nombre: String,
}

#[derive(Serialize)]
pub struct Oferta {
    servicios: Vec<Servicio>,
    profesionales: Vec<Profesional>,
}

/// La lista que no viene queda como está (el panel guarda servicios y profesionales por separado).
#[derive(Deserialize)]
pub struct CambioOferta {
    servicios: Option<Vec<Servicio>>,
    profesionales: Option<Vec<Profesional>>,
}

async fn oferta_de(db: &PgPool, empresa_id: i32) -> AppResult<Oferta> {
    let servicios = sqlx::query_as::<_, Servicio>(
        "SELECT id, nombre::text, duracion_min::int4, precio FROM servicio \
         WHERE empresa_id = $1 AND activo ORDER BY nombre, id",
    )
    .bind(empresa_id)
    .fetch_all(db)
    .await?;
    let profesionales = sqlx::query_as::<_, Profesional>(
        "SELECT id, nombre::text FROM profesional WHERE empresa_id = $1 AND activo ORDER BY nombre, id",
    )
    .bind(empresa_id)
    .fetch_all(db)
    .await?;
    Ok(Oferta {
        servicios,
        profesionales,
    })
}

pub async fn get_oferta(
    State(state): State<AppState>,
    Path(id_o_slug): Path<String>,
) -> AppResult<Json<Oferta>> {
    let id = resolver_empresa_id(&state.db, &id_o_slug).await?;
    Ok(Json(oferta_de(&state.db, id).await?))
}

fn nombre_item(que: &str, nombre: &str) -> AppResult<()> {
    let n = nombre.trim().chars().count();
    if n == 0 || n > 80 {
        return Err(AppError::BadRequest(format!(
            "El nombre del {que} es obligatorio (hasta 80 caracteres)"
        )));
    }
    Ok(())
}

fn validar(o: &CambioOferta) -> AppResult<()> {
    let servicios = o.servicios.as_deref().unwrap_or_default();
    let profesionales = o.profesionales.as_deref().unwrap_or_default();
    if servicios.len() > MAX_ITEMS || profesionales.len() > MAX_ITEMS {
        return Err(AppError::BadRequest(format!(
            "Se permiten hasta {MAX_ITEMS} servicios y {MAX_ITEMS} profesionales"
        )));
    }
    for s in servicios {
        nombre_item("servicio", &s.nombre)?;
        if !(5..=480).contains(&s.duracion_min) {
            return Err(AppError::BadRequest(format!(
                "La duración de \"{}\" debe estar entre 5 y 480 minutos",
                s.nombre.trim()
            )));
        }
        if s.precio.is_some_and(|p| !(0..=100_000_000).contains(&p)) {
            return Err(AppError::BadRequest(format!(
                "El precio de \"{}\" no es válido",
                s.nombre.trim()
            )));
        }
    }
    for p in profesionales {
        nombre_item("profesional", &p.nombre)?;
    }
    Ok(())
}

/// Reemplaza la lista: los que vienen con id se actualizan, los nuevos se crean y los que faltan se
/// dan de baja (no se borran: los turnos ya tomados siguen mostrando su servicio y profesional).
pub async fn update_oferta(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    AppJson(body): AppJson<CambioOferta>,
) -> AppResult<Json<Oferta>> {
    validar(&body)?;
    verificar_dueno(&state, &user, id).await?;

    let mut tx = state.db.begin().await?;
    if let Some(lista) = &body.servicios {
        reemplazar_servicios(&mut tx, id, lista).await?;
    }
    if let Some(lista) = &body.profesionales {
        reemplazar_profesionales(&mut tx, id, lista).await?;
    }
    tx.commit().await?;

    Ok(Json(oferta_de(&state.db, id).await?))
}

async fn reemplazar_servicios(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: i32,
    lista: &[Servicio],
) -> AppResult<()> {
    let mut servicios = Vec::new();
    for s in lista {
        let guardado = sqlx::query_scalar::<_, i32>(
            "UPDATE servicio SET nombre = $3, duracion_min = $4::int2, precio = $5 \
             WHERE id = $2 AND empresa_id = $1 AND activo RETURNING id",
        )
        .bind(id)
        .bind(s.id)
        .bind(s.nombre.trim())
        .bind(s.duracion_min)
        .bind(s.precio)
        .fetch_optional(&mut **tx)
        .await?;
        let sid = match guardado {
            Some(sid) => sid,
            None => {
                sqlx::query_scalar::<_, i32>(
                    "INSERT INTO servicio (empresa_id, nombre, duracion_min, precio) \
                     VALUES ($1, $2, $3::int2, $4) RETURNING id",
                )
                .bind(id)
                .bind(s.nombre.trim())
                .bind(s.duracion_min)
                .bind(s.precio)
                .fetch_one(&mut **tx)
                .await?
            }
        };
        servicios.push(sid);
    }
    sqlx::query("UPDATE servicio SET activo = false WHERE empresa_id = $1 AND activo AND NOT (id = ANY($2))")
        .bind(id)
        .bind(&servicios)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn reemplazar_profesionales(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: i32,
    lista: &[Profesional],
) -> AppResult<()> {
    let mut profesionales = Vec::new();
    for p in lista {
        let guardado = sqlx::query_scalar::<_, i32>(
            "UPDATE profesional SET nombre = $3 WHERE id = $2 AND empresa_id = $1 AND activo RETURNING id",
        )
        .bind(id)
        .bind(p.id)
        .bind(p.nombre.trim())
        .fetch_optional(&mut **tx)
        .await?;
        let pid = match guardado {
            Some(pid) => pid,
            None => {
                sqlx::query_scalar::<_, i32>(
                    "INSERT INTO profesional (empresa_id, nombre) VALUES ($1, $2) RETURNING id",
                )
                .bind(id)
                .bind(p.nombre.trim())
                .fetch_one(&mut **tx)
                .await?
            }
        };
        profesionales.push(pid);
    }
    sqlx::query("UPDATE profesional SET activo = false WHERE empresa_id = $1 AND activo AND NOT (id = ANY($2))")
        .bind(id)
        .bind(&profesionales)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
