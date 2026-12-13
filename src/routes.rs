use axum::{
    routing::{delete, get, post, put},
    Router,
};

use crate::handlers::{
    auth, difusiones, empresas, favoritos, health, imagenes, moderacion, publicidades, push,
    resumen, rubros, servicios, turnos, usuarios,
};
use crate::state::AppState;

pub fn build(state: AppState) -> Router {
    let api = Router::new()
        .nest(
            "/auth",
            Router::new()
                .route("/register", post(auth::register))
                .route("/login", post(auth::login))
                .route("/verificar-email", post(auth::verificar_email))
                .route("/reenviar-verificacion", post(auth::reenviar_verificacion))
                .route("/forgot-password", post(auth::forgot_password))
                .route("/reset-password", post(auth::reset_password)),
        )
        .nest(
            "/usuarios",
            Router::new()
                .route(
                    "/",
                    get(usuarios::get_usuarios).post(usuarios::crear_usuario),
                )
                .route("/yo", put(usuarios::actualizar_perfil))
                .route("/yo/eliminar", post(usuarios::eliminar_cuenta))
                .route("/:id", put(usuarios::gestionar_usuario))
                .route(
                    "/yo/recordatorio",
                    get(usuarios::get_recordatorio).put(usuarios::set_recordatorio),
                ),
        )
        .nest(
            "/rubros",
            Router::new()
                .route("/", get(rubros::get_rubros).post(rubros::crear_rubro))
                .route(
                    "/:id",
                    put(rubros::actualizar_rubro).delete(rubros::eliminar_rubro),
                ),
        )
        .nest(
            "/empresas",
            Router::new()
                .route(
                    "/",
                    get(empresas::get_empresas).post(empresas::create_empresa),
                )
                .route("/mapa", get(empresas::get_mapa))
                .route("/rubro/:rubro_id", get(empresas::get_empresas_by_rubro))
                .route(
                    "/horarios/:empresa_id",
                    get(empresas::get_horarios_by_empresa),
                )
                .route("/:id/horarios", put(empresas::update_horarios_empresa))
                .route(
                    "/:id/servicios",
                    get(servicios::get_oferta).put(servicios::update_oferta),
                )
                .route(
                    "/:id/turnos",
                    get(empresas::get_turnos_empresa).post(turnos::cargar_turno),
                )
                .route("/:id/resumen", get(resumen::get_resumen))
                .route("/:id/verificado", put(moderacion::set_verificado))
                .route("/:id/verificacion", put(moderacion::set_verificacion))
                .route("/:id/reportes", post(moderacion::crear_reporte))
                .route(
                    "/:id/calificaciones",
                    get(empresas::get_calificaciones).post(empresas::calificar_empresa),
                )
                .route(
                    "/:id/telefonos",
                    get(empresas::get_telefonos_by_empresa).put(empresas::update_telefonos_empresa),
                )
                .route(
                    "/:id",
                    get(empresas::get_empresa_by_id)
                        .put(empresas::update_empresa)
                        .delete(empresas::delete_empresa),
                ),
        )
        .route("/imagenes", post(imagenes::subir))
        .nest(
            "/publicidades",
            Router::new()
                .route("/", get(publicidades::listar).post(publicidades::crear))
                .route("/:id", delete(publicidades::eliminar))
                .route("/:id/estado", put(publicidades::cambiar_estado)),
        )
        .nest(
            "/difusiones",
            Router::new()
                .route("/", post(difusiones::crear).get(difusiones::listar))
                .route("/:id", delete(difusiones::eliminar))
                .route("/:id/estado", put(difusiones::cambiar_estado)),
        )
        .nest(
            "/reportes",
            Router::new()
                .route("/", get(moderacion::listar_reportes))
                .route("/:id/resolver", put(moderacion::resolver_reporte))
                .route("/:id/aprobar-reclamo", put(moderacion::aprobar_reclamo)),
        )
        .nest(
            "/push",
            Router::new()
                .route("/clave-publica", get(push::clave_publica))
                .route(
                    "/suscripciones",
                    post(push::suscribir).delete(push::desuscribir),
                ),
        )
        .nest(
            "/favoritos",
            Router::new().route("/", get(favoritos::listar)).route(
                "/:empresa_id",
                put(favoritos::agregar).delete(favoritos::quitar),
            ),
        )
        .nest(
            "/turnos",
            Router::new()
                .route("/reservar", post(turnos::reservar_turno))
                .route("/mis-turnos", get(turnos::get_mis_turnos))
                .route("/ocupados", get(turnos::get_turnos_ocupados))
                .route("/cancelar/:id", delete(turnos::cancelar_turno))
                .route("/:id/estado", put(turnos::marcar_asistencia)),
        );

    Router::new()
        .route("/", get(|| async { "✅ Backend corriendo correctamente" }))
        .route("/health", get(health::health))
        .route("/health/live", get(health::live))
        .nest("/api", api)
        .layer(axum::middleware::map_response(crate::errors::errores_en_json))
        .with_state(state)
}
