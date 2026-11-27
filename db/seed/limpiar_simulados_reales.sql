-- Quita los datos SIMULADOS (03_simulados.sql) de los comercios REALES importados
-- (origen 'todotrenque'), para publicar el sitio sin atribuirles a negocios reales reseñas, sellos,
-- horarios, promociones ni turnos inventados.
--
-- Cada comercio importado queda como ficha de contacto: nombre, dirección, teléfonos, descripción,
-- fotos y ubicación, sin dueño y sin turnos online, hasta que su dueño real se registre.
-- Los usuarios de prueba admin@, negocio@ y cliente@demo.com se conservan.
--
-- NO SE PUEDE DESHACER. Uso (con DATABASE_URL apuntando a la base):
--   node tools/apply_seed.mjs db/seed/limpiar_simulados_reales.sql

BEGIN;

CREATE TEMP TABLE _reales ON COMMIT DROP AS
SELECT id FROM empresa WHERE origen = 'todotrenque';

DELETE FROM publicidad       WHERE empresa_id IN (SELECT id FROM _reales);
DELETE FROM calificacion     WHERE empresa_id IN (SELECT id FROM _reales);
DELETE FROM turno            WHERE empresa_id IN (SELECT id FROM _reales);
DELETE FROM empresa_etiqueta WHERE empresa_id IN (SELECT id FROM _reales);
DELETE FROM horario_empresa  WHERE empresa_id IN (SELECT id FROM _reales);

UPDATE empresa SET
  usuario_id = NULL,
  turnos_habilitados = false,
  verificado = false,
  verificado_estado = 'sin_solicitar',
  cuit = NULL,
  url_cuit = NULL,
  motivo_rechazo = NULL,
  slogan = NULL
WHERE id IN (SELECT id FROM _reales);

-- Dueños y clientes inventados (dueno001@..., cliente01@demo.tl360.test): ya no tienen datos.
DELETE FROM usuario WHERE email LIKE '%@demo.tl360.test';

COMMIT;
