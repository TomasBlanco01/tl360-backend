-- Imágenes subidas (fotos del local, publicidades, difusiones): el front las achica y las pasa a
-- WebP (o JPEG si el navegador no sabe) antes de subirlas, así que pesan decenas de KB.
CREATE TABLE imagen (
    id          serial PRIMARY KEY,
    usuario_id  integer REFERENCES usuario(id) ON DELETE SET NULL,
    tipo        varchar(20) NOT NULL CHECK (tipo IN ('image/webp', 'image/jpeg', 'image/png')),
    datos       bytea NOT NULL CHECK (octet_length(datos) <= 262144),
    creada_en   timestamptz NOT NULL DEFAULT now()
);

-- Servicios del comercio, cada uno con su duración (corte 30 min, color 90 min).
CREATE TABLE servicio (
    id            serial PRIMARY KEY,
    empresa_id    integer NOT NULL REFERENCES empresa(id) ON DELETE CASCADE,
    nombre        varchar(80) NOT NULL CHECK (char_length(btrim(nombre)) > 0),
    duracion_min  smallint NOT NULL CHECK (duracion_min BETWEEN 5 AND 480),
    precio        integer CHECK (precio >= 0), -- en pesos
    -- Se dan de baja sin borrarse: los turnos ya tomados los siguen nombrando.
    activo        boolean NOT NULL DEFAULT true
);
CREATE INDEX idx_servicio_empresa ON servicio (empresa_id) WHERE activo;

-- Profesionales que atienden en el comercio: cada uno tiene su propia agenda.
CREATE TABLE profesional (
    id          serial PRIMARY KEY,
    empresa_id  integer NOT NULL REFERENCES empresa(id) ON DELETE CASCADE,
    nombre      varchar(80) NOT NULL CHECK (char_length(btrim(nombre)) > 0),
    activo      boolean NOT NULL DEFAULT true
);
CREATE INDEX idx_profesional_empresa ON profesional (empresa_id) WHERE activo;

-- duracion_min guarda la duración al reservar (NULL = la grilla del comercio, como antes).
ALTER TABLE turno
    ADD COLUMN servicio_id integer REFERENCES servicio(id),
    ADD COLUMN profesional_id integer REFERENCES profesional(id),
    ADD COLUMN duracion_min smallint CHECK (duracion_min BETWEEN 5 AND 480);

-- Con varios profesionales, dos turnos pueden empezar a la misma hora. Los solapamientos de
-- duraciones distintas los controla la API (con la fila del comercio bloqueada).
DROP INDEX turno_slot_activo_uq;
CREATE UNIQUE INDEX turno_slot_activo_uq
    ON turno (empresa_id, COALESCE(profesional_id, 0), fecha, hora) WHERE estado_turno_id <> 2;
