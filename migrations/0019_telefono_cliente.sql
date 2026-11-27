-- Teléfono del cliente para que el comercio le recuerde el turno por WhatsApp: el de su cuenta
-- (opcional, en Mis datos) o el que deja quien agenda sin cuenta en el mostrador.
ALTER TABLE usuario ADD COLUMN telefono VARCHAR(20);
ALTER TABLE turno ADD COLUMN cliente_telefono VARCHAR(20);
