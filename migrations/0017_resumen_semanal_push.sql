-- RF-14: resumen semanal por push al dueño del comercio. Guarda el lunes de la última semana
-- avisada, para no repetir el aviso aunque el servidor se reinicie.
ALTER TABLE empresa ADD COLUMN resumen_semana_enviado DATE;
