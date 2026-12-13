-- Habilita los turnos online en TODOS los comercios de los rubros que atienden con turno
-- (03_simulados.sql solo los activa en 200). No toca los que ya los tienen ni los horarios.
--
-- Datos de demostración: los comercios que se suman siguen sin dueño, así que se pueden reclamar,
-- pero nadie ve sus turnos desde el panel hasta que alguien los administre.
-- Se puede correr más de una vez. Para deshacerlo:
--   UPDATE empresa SET turnos_habilitados = false WHERE usuario_id IS NULL AND origen = 'todotrenque';

UPDATE empresa e
SET turnos_habilitados = true,
    duracion_turno_min = COALESCE(e.duracion_turno_min,
                                  CASE WHEN r.nombre IN ('Canchas', 'Psicólogos', 'Masajistas', 'Tatuaje') THEN 60 ELSE 30 END)
FROM rubro r
WHERE r.id = e.rubro_id
  AND NOT e.turnos_habilitados
  AND EXISTS (SELECT 1 FROM horario_empresa h WHERE h.empresa_id = e.id)
  AND r.nombre IN (
    -- belleza y bienestar
    'Barberías', 'Cosmiatría', 'Depilación', 'Estética', 'Manicuria', 'Maquillajes', 'Masajistas',
    'Peluquerías', 'Pilates', 'Reiki', 'Tatuaje', 'Terapias Alternativas', 'Yoga',
    -- salud
    'Alergistas', 'Cardiólogos', 'Cirujanos', 'Consultorios Médicos', 'Dermatologos', 'Diabetólogos',
    'Diagnóstico Por Imágen', 'Endocrinólogos', 'Fisioterapeutas', 'Flebología', 'Fonoaudiologia',
    'Gastroenterólogos', 'Ginecología', 'Hematología', 'Infectología', 'Kinesiólogos',
    'Medicina Laboral', 'Médicos clínicos', 'Nefrología', 'Neumonología', 'Neurocirujanos',
    'Nutricionistas', 'Odontólogos', 'Oftalmólogos', 'Oncología', 'Osteopatía',
    'Otorrinolaringólogos', 'Pediatras', 'Podología', 'Psicólogos', 'Psicopedagogos', 'Psiquiatras',
    'Radiólogos', 'Reumatologos', 'Terapeutas', 'Terapista Ocupacional', 'Tocoginecología',
    'Traumatólogos', 'Urólogos',
    -- mascotas
    'Estéticas Mascotas', 'Peluquerías Canina', 'Veterinarias',
    -- profesionales, deporte y otros
    'Abogados', 'Canchas', 'Contadores', 'Escribanías', 'Gimnasios', 'Lavaderos de Autos'
  );
