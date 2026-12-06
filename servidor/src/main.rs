use serv_cuentas_claras::infraestructura::{
    EmisorTokensJwt, GeneradorIdsUuid, HasherArgon2, RelojSistema, RepositorioAmistadesPostgres,
    RepositorioGastosPostgres, RepositorioGruposPostgres, RepositorioMiembrosPostgres,
    RepositorioRegistroCambiosPostgres, RepositorioUsuariosPostgres,
};

use infraestructura::identificador_dispositivo::IdentificadorDispositivoArchivo;
use serv_cuentas_claras::routes::{self, EstadoServidor};
use std::env;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    // Inicializar el identificador de dispositivo (se genera una vez y persiste en disco)
    let ruta_archivo = PathBuf::from("device_id.txt");
    let _dispositivo_adapter = IdentificadorDispositivoArchivo::new(ruta_archivo)
        .expect("No se pudo inicializar el identificador de dispositivo");

    // Raíz de composición del servidor: aquí, y solo aquí, se eligen las
    // implementaciones reales de los puertos. La configuración sale de
    // variables de entorno (ver servidor/.env.example).
    let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| {
        fallar("Falta la variable de entorno DATABASE_URL (ver servidor/.env.example).")
    });

    // Conecta a Postgres y aplica las migraciones pendientes. No se imprime
    // la URL: lleva la contraseña de la base de datos.
    let repositorio = RepositorioUsuariosPostgres::conectar(&database_url)
        .await
        .unwrap_or_else(|error| fallar(&format!("No se pudo preparar Postgres: {error}")));

    // Los repositorios sociales utilizan la misma base de datos
    // compartida del servidor. Mismo tiempo de espera que la conexión
    // principal: Neon puede tardar en despertar.
    let pool_social = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(serv_cuentas_claras::configuracion::ESPERA_POOL)
        .connect(&database_url)
        .await
        .expect("No se pudo conectar a Postgres para los repositorios sociales");

    let repositorio_amistades = RepositorioAmistadesPostgres::nuevo(pool_social.clone());

    let repositorio_grupos = RepositorioGruposPostgres::nuevo(pool_social.clone());

    let repositorio_miembros = RepositorioMiembrosPostgres::nuevo(pool_social.clone());

    let repositorio_gastos = RepositorioGastosPostgres::nuevo(pool_social.clone());

    let repositorio_cambios = RepositorioRegistroCambiosPostgres::nuevo(pool_social);

    // Secreto y vigencia del token: JWT_SECRETO y JWT_VIGENCIA_MINUTOS.
    let tokens =
        EmisorTokensJwt::desde_entorno().unwrap_or_else(|error| fallar(&error.to_string()));

    let app = routes::crear_router_con_estado(EstadoServidor {
        repositorio: Arc::new(repositorio),

        amistades: Arc::new(repositorio_amistades),

        grupos: Arc::new(repositorio_grupos),

        miembros: Arc::new(repositorio_miembros),

        hasher: Arc::new(HasherArgon2::nuevo()),

        tokens: Arc::new(tokens),

        reloj: Arc::new(RelojSistema),

        generador_ids: Arc::new(GeneradorIdsUuid),

        gastos: Arc::new(repositorio_gastos),

        cambios: Arc::new(repositorio_cambios),
    });

    // Registro de peticiones en la terminal, sin contrasenas ni tokens
    let app =
        routes::con_registro_de_peticiones(app, Arc::new(|linea| println!("[petición] {linea}")));

    // Dirección de escucha: siempre 0.0.0.0:<PORT>. Render asigna el
    // puerto por la variable de entorno PORT y solo enruta tráfico a
    // 0.0.0.0 (ver servidor/src/configuracion.rs).
    let direction = serv_cuentas_claras::configuracion::direccion_de_escucha();

    // Abre un listener TCP en la dirección configurada.
    let listener = tokio::net::TcpListener::bind(&direction).await.unwrap();

    println!("Servidor ejecutándose en http://{}", direction);

    // Inicia el servidor Axum utilizando el listener y el router configurado.
    axum::serve(listener, app).await.unwrap();
}

/// Error de configuración al arrancar: mensaje claro y salida con código 1,
/// en lugar de un `panic` con traza.
fn fallar(mensaje: &str) -> ! {
    eprintln!("Error al iniciar el servidor: {mensaje}");
    process::exit(1);
}
