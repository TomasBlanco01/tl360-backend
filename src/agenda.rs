//! Reglas de agenda de los turnos, como funciones puras (sin base de datos) para poder probarlas.
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc, Weekday};

/// Paso de la grilla cuando el comercio no definió `duracion_turno_min` (el front usa el mismo).
pub const PASO_POR_DEFECTO_MIN: i32 = 30;

/// Hasta cuántos días antes se puede reservar (el front usa el mismo).
pub const MAX_DIAS_ANTICIPACION: i64 = 365;

/// Turnos próximos que un cliente puede tener a la vez en un mismo comercio, para que nadie acapare la
/// agenda. El comercio puede agendarle más desde el mostrador.
pub const MAX_TURNOS_PROXIMOS: i64 = 3;

/// Hora local de Argentina (UTC-3 todo el año).
pub fn ahora_local() -> NaiveDateTime {
    (Utc::now() - Duration::hours(3)).naive_utc()
}

pub fn nombre_dia(fecha: NaiveDate) -> &'static str {
    match fecha.weekday() {
        Weekday::Mon => "Lunes",
        Weekday::Tue => "Martes",
        Weekday::Wed => "Miércoles",
        Weekday::Thu => "Jueves",
        Weekday::Fri => "Viernes",
        Weekday::Sat => "Sábado",
        Weekday::Sun => "Domingo",
    }
}

/// Domingo de Pascua (algoritmo gregoriano anónimo): Carnaval y Viernes Santo dependen de él.
fn pascua(anio: i32) -> NaiveDate {
    let (a, b, c) = (anio % 19, anio / 100, anio % 100);
    let h = (19 * a + b - b / 4 - (8 * b + 13) / 25 + 15) % 30;
    let i = (a + 11 * h) / 319;
    let j = (2 * (b % 4) + 2 * (c / 4) - c % 4 - h + i + 32) % 7;
    let mes = (h - i + j + 90) / 25;
    let dia = (h - i + j + mes + 19) % 32;
    NaiveDate::from_ymd_opt(anio, mes as u32, dia as u32).expect("fecha de Pascua válida")
}

/// Feriado nacional (Ley 27.399): los fijos, Carnaval, Viernes Santo y los trasladables, que si caen
/// martes o miércoles pasan al lunes anterior y si caen jueves o viernes, al siguiente. El front usa
/// la misma regla.
/// shortcut: no incluye puentes turísticos ni feriados por decreto; si hacen falta, tabla de feriados.
pub fn es_feriado(fecha: NaiveDate) -> bool {
    const FIJOS: [(u32, u32); 9] = [
        (1, 1),
        (24, 3),
        (2, 4),
        (1, 5),
        (25, 5),
        (20, 6),
        (9, 7),
        (8, 12),
        (25, 12),
    ];
    const TRASLADABLES: [(u32, u32); 4] = [(17, 6), (17, 8), (12, 10), (20, 11)];
    if FIJOS.contains(&(fecha.day(), fecha.month()))
        || [-48, -47, -2].contains(&(fecha - pascua(fecha.year())).num_days())
    {
        return true;
    }
    TRASLADABLES.iter().any(|&(dia, mes)| {
        NaiveDate::from_ymd_opt(fecha.year(), mes, dia).is_some_and(|original| {
            let corrimiento = match original.weekday() {
                Weekday::Tue => -1,
                Weekday::Wed => -2,
                Weekday::Thu => 4,
                Weekday::Fri => 3,
                _ => 0,
            };
            fecha == original + Duration::days(corrimiento)
        })
    })
}

pub fn minutos(t: NaiveTime) -> i32 {
    (t.hour() * 60 + t.minute()) as i32
}

/// Un turno es válido si no es feriado, el comercio atiende ese día, el horario cae dentro de una franja,
/// entra completo antes del cierre y coincide con la grilla (inicio de franja + múltiplos de la
/// duración del turno). `duracion_min` es la del servicio elegido: un color de 90 min se ofrece a las
/// 09:00, 10:30, 12:00. Sin servicio, el turno dura un paso del comercio (`paso_min`).
pub fn validar_slot(
    fecha: NaiveDate,
    hora: NaiveTime,
    paso_min: Option<i32>,
    duracion_min: Option<i32>,
    franjas_del_dia: &[(NaiveTime, NaiveTime)],
    ahora: NaiveDateTime,
) -> Result<(), String> {
    if fecha.and_time(hora) <= ahora {
        return Err("El horario del turno ya pasó".into());
    }
    if fecha - ahora.date() > Duration::days(MAX_DIAS_ANTICIPACION) {
        return Err("Solo se puede reservar hasta un año antes".into());
    }
    if es_feriado(fecha) {
        return Err("Ese día es feriado nacional: no se toman turnos".into());
    }
    if franjas_del_dia.is_empty() {
        return Err(format!(
            "El comercio no atiende los {}",
            nombre_dia(fecha).to_lowercase()
        ));
    }
    let paso = paso_min.filter(|p| *p > 0).unwrap_or(PASO_POR_DEFECTO_MIN);
    let duracion = duracion_min.filter(|d| *d > 0).unwrap_or(paso);
    let m = minutos(hora);
    let encaja = hora.second() == 0
        && franjas_del_dia.iter().any(|(ini, fin)| {
            let (i, f) = (minutos(*ini), minutos(*fin));
            m >= i && m + duracion <= f && (m - i) % duracion == 0
        });
    if encaja {
        Ok(())
    } else {
        Err(
            "Ese horario no está disponible: elegí uno de los horarios de atención del comercio"
                .into(),
        )
    }
}

/// RF-05: solo se puede cancelar con una anticipación mínima respecto del horario del turno.
pub fn puede_cancelar(
    ahora: NaiveDateTime,
    fecha: NaiveDate,
    hora: NaiveTime,
    anticipacion_min: i32,
) -> bool {
    fecha.and_time(hora) - ahora >= Duration::minutes(anticipacion_min as i64)
}

pub fn texto_anticipacion(min: i32) -> String {
    if min > 0 && min % 60 == 0 {
        let h = min / 60;
        format!("{h} hora{}", if h == 1 { "" } else { "s" })
    } else {
        format!("{min} minutos")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }
    fn d(y: i32, m: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, dia).unwrap()
    }
    // "Ahora" de las pruebas: lunes 2026-10-05 a las 08:00
    fn ahora() -> NaiveDateTime {
        d(2026, 10, 5).and_time(t(8, 0))
    }
    // Un lunes hábil (el 12 de octubre es feriado)
    fn lunes() -> NaiveDate {
        d(2026, 10, 19)
    }
    fn franjas() -> Vec<(NaiveTime, NaiveTime)> {
        vec![(t(9, 0), t(12, 0)), (t(16, 0), t(20, 0))]
    }

    #[test]
    fn nombra_los_dias_en_espaniol() {
        assert_eq!(nombre_dia(d(2026, 10, 5)), "Lunes");
        assert_eq!(nombre_dia(d(2026, 10, 7)), "Miércoles");
        assert_eq!(nombre_dia(d(2026, 10, 10)), "Sábado");
        assert_eq!(nombre_dia(d(2026, 10, 11)), "Domingo");
    }

    #[test]
    fn acepta_horarios_de_la_grilla() {
        for h in [t(9, 0), t(9, 30), t(11, 30), t(16, 0), t(19, 30)] {
            assert!(
                validar_slot(lunes(), h, Some(30), None, &franjas(), ahora()).is_ok(),
                "{h}"
            );
        }
    }

    #[test]
    fn reconoce_los_feriados_nacionales() {
        for (a, m, dia) in [
            (2026, 12, 25),
            (2027, 1, 1),
            (2026, 2, 16), // lunes de Carnaval
            (2026, 2, 17),
            (2026, 4, 3),   // Viernes Santo
            (2026, 6, 15),  // Güemes: el 17 es miércoles
            (2026, 10, 12), // cae lunes
            (2026, 11, 23), // Soberanía: el 20 es viernes
            (2025, 11, 24), // el 20 es jueves
            (2025, 6, 16),  // el 17 es martes
        ] {
            assert!(es_feriado(d(a, m, dia)), "{a}-{m}-{dia}");
        }
        // el día original de un feriado trasladado es hábil
        for (a, m, dia) in [
            (2026, 6, 17),
            (2026, 11, 20),
            (2026, 12, 24),
            (2026, 10, 19),
        ] {
            assert!(!es_feriado(d(a, m, dia)), "{a}-{m}-{dia}");
        }
        let e = validar_slot(
            d(2026, 12, 25),
            t(10, 0),
            Some(30),
            None,
            &franjas(),
            ahora(),
        )
        .unwrap_err();
        assert!(e.contains("feriado"), "{e}");
    }

    #[test]
    fn rechaza_dias_sin_atencion() {
        let e = validar_slot(lunes(), t(10, 0), Some(30), None, &[], ahora()).unwrap_err();
        assert!(e.contains("no atiende"), "{e}");
    }

    #[test]
    fn rechaza_fuera_de_franja() {
        for h in [t(3, 0), t(8, 30), t(12, 0), t(13, 0), t(20, 0), t(23, 30)] {
            assert!(
                validar_slot(lunes(), h, Some(30), None, &franjas(), ahora()).is_err(),
                "{h}"
            );
        }
    }

    #[test]
    fn rechaza_horarios_desalineados() {
        assert!(validar_slot(lunes(), t(9, 7), Some(30), None, &franjas(), ahora()).is_err());
        assert!(validar_slot(lunes(), t(9, 15), Some(30), None, &franjas(), ahora()).is_err());
        assert!(validar_slot(lunes(), t(9, 15), Some(15), None, &franjas(), ahora()).is_ok());
    }

    #[test]
    fn el_turno_debe_terminar_antes_del_cierre() {
        // turnos de 45 min desde las 09:00: 09:00, 09:45, 10:30, 11:15 (termina 12:00); 11:30 no entra
        assert!(validar_slot(lunes(), t(11, 15), Some(45), None, &franjas(), ahora()).is_ok());
        assert!(validar_slot(lunes(), t(11, 30), Some(45), None, &franjas(), ahora()).is_err());
        // la grilla arranca en el inicio de CADA franja, no a las 00:00
        assert!(validar_slot(lunes(), t(16, 45), Some(45), None, &franjas(), ahora()).is_ok());
    }

    #[test]
    fn sin_duracion_usa_el_paso_por_defecto() {
        assert!(validar_slot(lunes(), t(9, 30), None, None, &franjas(), ahora()).is_ok());
        assert!(validar_slot(lunes(), t(9, 15), None, None, &franjas(), ahora()).is_err());
        assert!(validar_slot(lunes(), t(9, 30), Some(0), None, &franjas(), ahora()).is_ok());
    }

    #[test]
    fn rechaza_el_pasado() {
        let hoy = d(2026, 10, 5);
        assert!(validar_slot(hoy, t(9, 0), Some(30), None, &franjas(), ahora()).is_ok());
        assert!(validar_slot(
            hoy,
            t(8, 0),
            Some(30),
            None,
            &[(t(8, 0), t(12, 0))],
            ahora()
        )
        .is_err());
        assert!(validar_slot(d(2020, 1, 6), t(9, 0), Some(30), None, &franjas(), ahora()).is_err());
    }

    #[test]
    fn un_servicio_largo_debe_entrar_antes_del_cierre() {
        // servicio de 90 en la franja 09-12: 09:00 y 10:30 (termina 12:00); 11:00 no entra
        assert!(validar_slot(lunes(), t(9, 0), Some(30), Some(90), &franjas(), ahora()).is_ok());
        assert!(validar_slot(lunes(), t(10, 30), Some(30), Some(90), &franjas(), ahora()).is_ok());
        assert!(validar_slot(lunes(), t(11, 0), Some(30), Some(90), &franjas(), ahora()).is_err());
    }

    #[test]
    fn la_grilla_avanza_segun_la_duracion_del_servicio() {
        // un color de 90 no se ofrece a las 09:30 aunque el comercio tenga turnos de 30
        assert!(validar_slot(lunes(), t(9, 30), Some(30), Some(90), &franjas(), ahora()).is_err());
        // uno de 45: 09:00, 09:45, 10:30
        assert!(validar_slot(lunes(), t(9, 45), Some(30), Some(45), &franjas(), ahora()).is_ok());
        assert!(validar_slot(lunes(), t(9, 30), Some(30), Some(45), &franjas(), ahora()).is_err());
    }

    #[test]
    fn rechaza_segundos_sueltos() {
        let raro = NaiveTime::from_hms_opt(9, 30, 15).unwrap();
        assert!(validar_slot(lunes(), raro, Some(30), None, &franjas(), ahora()).is_err());
    }

    #[test]
    fn cancelacion_exige_la_anticipacion() {
        let dia = d(2026, 10, 5);
        let hora = t(12, 0);
        assert!(puede_cancelar(ahora(), dia, hora, 120)); // faltan 4 h
        assert!(puede_cancelar(dia.and_time(t(10, 0)), dia, hora, 120)); // faltan justo 2 h
        assert!(!puede_cancelar(dia.and_time(t(10, 1)), dia, hora, 120)); // faltan 1 h 59 min
        assert!(!puede_cancelar(dia.and_time(t(13, 0)), dia, hora, 120)); // ya pasó
        assert!(puede_cancelar(dia.and_time(t(11, 59)), dia, hora, 0)); // sin anticipación configurada
    }

    #[test]
    fn textos_de_anticipacion() {
        assert_eq!(texto_anticipacion(120), "2 horas");
        assert_eq!(texto_anticipacion(60), "1 hora");
        assert_eq!(texto_anticipacion(90), "90 minutos");
    }
}
