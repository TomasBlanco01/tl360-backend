-- RF-01: el teléfono del usuario pasa a ser obligatorio al registrarse (y no se puede borrar desde
-- Mi cuenta): el comercio lo usa para avisarle al cliente de su turno. Lo exige la API; la columna
-- sigue admitiendo NULL solo por las cuentas creadas antes de este cambio, que lo completan al
-- editar sus datos (un NOT NULL haría fallar cualquier actualización de esas filas).
COMMENT ON COLUMN usuario.telefono IS
    'Obligatorio desde el registro (lo valida la API). NULL solo en cuentas anteriores a la migración 0022.';
