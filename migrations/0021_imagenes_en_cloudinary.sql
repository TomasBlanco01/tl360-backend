-- Las imágenes subidas pasan a guardarse en Cloudinary: la base conserva solo su URL (en
-- foto_empresa.url, publicidad.url_imagen y difusion.url_imagen). La tabla con los archivos se
-- borra solo si está vacía, para no perder imágenes ya subidas: esas hay que pasarlas antes a
-- Cloudinary y borrar la tabla a mano.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM imagen) THEN
        DROP TABLE imagen;
    END IF;
END $$;
