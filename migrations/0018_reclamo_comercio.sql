-- Un comerciante pide la titularidad de una ficha sin dueño (las importadas del directorio). Viaja
-- por la bandeja de reportes para que el superadmin lo revise antes de asignarla.
ALTER TABLE reporte ADD COLUMN es_reclamo BOOLEAN NOT NULL DEFAULT false;
