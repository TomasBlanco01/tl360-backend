//! RF-03: recordatorio push de turnos. Un proceso liviano revisa cada 15 minutos los turnos
//! confirmados dentro de la anticipación elegida por cada cliente, avisa a quienes tienen push y
//! marca el turno para no repetir el aviso. Solo corre si Web Push está configurado. Sin
//! preferencia configurada se usan 24 h.
//! RF-14: el mismo proceso manda a cada dueño suscripto un resumen de los turnos de la semana.

use std::time::Duration;

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime};
use sqlx::{FromRow, PgPool};

use crate::agenda::ahora_local;
use crate::push::Notificacion;
use crate::state::AppState;

#[derive(FromRow)]
pub struct Recordatorio {
    pub turno_id: i32,
    pub usuario_id: i32,
    pub empresa_nombre: String,
    pub fecha: NaiveDate,
    pub hora: NaiveTime,
}

pub fn bucle(state: AppState) {
    tokio::spawn(async move {
        let mut intervalo = tokio::time::interval(Duration::from_secs(15 * 60));
        loop {
            intervalo.tick().await;
            let enviados = enviar_pendientes(&state).await;
            if enviados > 0 {
                tracing::info!("recordatorios push enviados: {enviados}");
            }
            let resumenes = enviar_resumenes(&state).await;
            if resumenes > 0 {
                tracing::info!("resúmenes semanales push enviados: {resumenes}");
            }
        }
    });
}

async fn enviar_pendientes(state: &AppState) -> usize {
    let desde = ahora_local();
    let turnos = match pendientes(&state.db, desde).await {
        Ok(turnos) => turnos,
        Err(e) => {
            tracing::warn!("no se pudieron buscar turnos para recordar: {e}");
            return 0;
        }
    };
    let mut enviados = 0;
    for turno in turnos {
        let cuerpo = format!(
            "{} a las {} en {}",
            cuando(turno.fecha, desde.date()),
            turno.hora.format("%H:%M"),
            turno.empresa_nombre
        );
        let notificacion = Notificacion {
            titulo: "Recordatorio de turno",
            cuerpo: &cuerpo,
            url: "/cuenta",
        };
        state
            .push
            .enviar_a_usuario(&state.db, turno.usuario_id, &notificacion)
            .await;
        if let Err(e) = marcar_enviado(&state.db, turno.turno_id).await {
            tracing::warn!(
                "no se pudo marcar el recordatorio del turno {}: {e}",
                turno.turno_id
            );
        }
        enviados += 1;
    }
    enviados
}

/// La anticipación llega a una semana: más allá de mañana se dice la fecha.
fn cuando(fecha: NaiveDate, hoy: NaiveDate) -> String {
    match (fecha - hoy).num_days() {
        0 => "Hoy".into(),
        1 => "Mañana".into(),
        _ => format!(
            "El {} {}",
            crate::agenda::nombre_dia(fecha).to_lowercase(),
            fecha.format("%d/%m")
        ),
    }
}

/// Turnos confirmados que ya entraron en la ventana de anticipación de cada cliente y cuyos
/// dueños tienen al menos un dispositivo suscripto.
pub async fn pendientes(
    db: &PgPool,
    desde: NaiveDateTime,
) -> Result<Vec<Recordatorio>, sqlx::Error> {
    sqlx::query_as::<_, Recordatorio>(
        "SELECT t.id AS turno_id, t.usuario_id, e.nombre AS empresa_nombre, t.fecha, t.hora \
         FROM turno t \
         JOIN empresa e ON e.id = t.empresa_id \
         JOIN usuario u ON u.id = t.usuario_id \
         WHERE t.estado_turno_id = 1 AND t.recordatorio_enviado_en IS NULL \
           AND (t.fecha + t.hora) > $1 \
           AND (t.fecha + t.hora) <= $1 + make_interval(hours => u.recordatorio_horas) \
           AND EXISTS (SELECT 1 FROM push_suscripcion p WHERE p.usuario_id = t.usuario_id) \
         ORDER BY t.fecha, t.hora LIMIT 200",
    )
    .bind(desde)
    .fetch_all(db)
    .await
}

/// RF-14: lunes de la semana a resumir, desde el lunes a las 8. Si el servidor estaba dormido el
/// lunes, el aviso sale apenas despierta durante esa semana.
pub fn semana_a_resumir(ahora: NaiveDateTime) -> Option<NaiveDate> {
    let hoy = ahora.date();
    let lunes = hoy - chrono::Duration::days(hoy.weekday().num_days_from_monday().into());
    (hoy > lunes || ahora.time() >= NaiveTime::from_hms_opt(8, 0, 0)?).then_some(lunes)
}

#[derive(FromRow)]
pub struct ResumenSemanal {
    pub usuario_id: i32,
    pub empresa_nombre: String,
    pub turnos: i64,
}

/// Marca la semana como avisada y devuelve, por comercio con dueño suscripto a push, cuántos turnos
/// (no cancelados) tiene esa semana. Marcar en el mismo UPDATE evita avisos repetidos.
pub async fn resumenes_pendientes(
    db: &PgPool,
    lunes: NaiveDate,
) -> Result<Vec<ResumenSemanal>, sqlx::Error> {
    sqlx::query_as::<_, ResumenSemanal>(
        "WITH a_enviar AS ( \
            UPDATE empresa e SET resumen_semana_enviado = $1 \
            WHERE e.usuario_id IS NOT NULL \
              AND (e.resumen_semana_enviado IS NULL OR e.resumen_semana_enviado < $1) \
              AND EXISTS (SELECT 1 FROM push_suscripcion p WHERE p.usuario_id = e.usuario_id) \
            RETURNING e.id, e.usuario_id, e.nombre) \
         SELECT a.usuario_id, a.nombre AS empresa_nombre, \
                (SELECT COUNT(*) FROM turno t WHERE t.empresa_id = a.id \
                   AND t.fecha BETWEEN $1 AND $1 + 6 AND t.estado_turno_id <> 2) AS turnos \
         FROM a_enviar a",
    )
    .bind(lunes)
    .fetch_all(db)
    .await
}

async fn enviar_resumenes(state: &AppState) -> usize {
    let Some(lunes) = semana_a_resumir(ahora_local()) else {
        return 0;
    };
    let resumenes = match resumenes_pendientes(&state.db, lunes).await {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("no se pudieron preparar los resúmenes semanales: {e}");
            return 0;
        }
    };
    for r in &resumenes {
        let cuerpo = match r.turnos {
            0 => format!("{}: todavía no tenés turnos esta semana.", r.empresa_nombre),
            1 => format!("{}: tenés 1 turno reservado esta semana.", r.empresa_nombre),
            n => format!(
                "{}: tenés {n} turnos reservados esta semana.",
                r.empresa_nombre
            ),
        };
        let notificacion = Notificacion {
            titulo: "Tu semana en TL360",
            cuerpo: &cuerpo,
            url: "/negocio",
        };
        state
            .push
            .enviar_a_usuario(&state.db, r.usuario_id, &notificacion)
            .await;
    }
    resumenes.len()
}

pub async fn marcar_enviado(db: &PgPool, turno_id: i32) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE turno SET recordatorio_enviado_en = now() WHERE id = $1")
        .bind(turno_id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_texto_del_recordatorio_dice_cuando_es() {
        let hoy = NaiveDate::from_ymd_opt(2026, 10, 19).unwrap();
        assert_eq!(cuando(hoy, hoy), "Hoy");
        assert_eq!(cuando(hoy + chrono::Duration::days(1), hoy), "Mañana");
        assert_eq!(
            cuando(hoy + chrono::Duration::days(3), hoy),
            "El jueves 22/10"
        );
    }

    #[test]
    fn el_resumen_semanal_sale_desde_el_lunes_a_las_8() {
        let lunes = NaiveDate::from_ymd_opt(2026, 11, 23).unwrap();
        let a_las = |d: NaiveDate, h| d.and_hms_opt(h, 0, 0).unwrap();
        assert_eq!(semana_a_resumir(a_las(lunes, 7)), None);
        assert_eq!(semana_a_resumir(a_las(lunes, 8)), Some(lunes));
        let domingo = lunes + chrono::Duration::days(6);
        assert_eq!(semana_a_resumir(a_las(domingo, 23)), Some(lunes));
    }
}
