use dominio::cambio::MonedaCreada;
use dominio::libro::{
    CategoriaArchivada, CategoriaCreada, CategoriaEliminada, CategoriaRenombrada, CuentaCreada,
    GastoDeGrupoAplicado, MonedaBaseCambiada, MovimientoCorregido, MovimientoRegistrado,
    PresupuestoDefinido, PresupuestoQuitado, TasaEliminada, TasaRegistrada,
};

/// Datos específicos de cualquiera de los eventos que forman parte
/// del libro local de Cuentas Claras.
///
/// La capa de aplicación trabaja con un único almacén de eventos,
/// por lo que este enum permite guardar y recuperar distintos tipos
/// de eventos sin acoplar el puerto a uno solo de ellos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatosEvento {
    CuentaCreada(CuentaCreada),
    CategoriaCreada(CategoriaCreada),
    CategoriaRenombrada(CategoriaRenombrada),
    CategoriaArchivada(CategoriaArchivada),
    CategoriaEliminada(CategoriaEliminada),
    PresupuestoDefinido(PresupuestoDefinido),
    PresupuestoQuitado(PresupuestoQuitado),
    MovimientoRegistrado(MovimientoRegistrado),
    MovimientoCorregido(MovimientoCorregido),
    TasaRegistrada(TasaRegistrada),
    TasaEliminada(TasaEliminada),
    MonedaBaseCambiada(MonedaBaseCambiada),
    MonedaCreada(MonedaCreada),
    /// Una parte de gasto de grupo ya aplicada localmente.
    GastoDeGrupoAplicado(GastoDeGrupoAplicado),
}

impl DatosEvento {
    /// Devuelve el nombre estable con el que el evento se persiste
    /// en la columna `tipo` del almacén.
    pub fn tipo(&self) -> &'static str {
        match self {
            DatosEvento::CuentaCreada(_) => CuentaCreada::TIPO,
            DatosEvento::CategoriaCreada(_) => CategoriaCreada::TIPO,
            DatosEvento::CategoriaRenombrada(_) => CategoriaRenombrada::TIPO,
            DatosEvento::CategoriaArchivada(_) => CategoriaArchivada::TIPO,
            DatosEvento::CategoriaEliminada(_) => CategoriaEliminada::TIPO,
            DatosEvento::PresupuestoDefinido(_) => PresupuestoDefinido::TIPO,
            DatosEvento::PresupuestoQuitado(_) => PresupuestoQuitado::TIPO,
            DatosEvento::MovimientoRegistrado(_) => MovimientoRegistrado::TIPO,
            DatosEvento::MovimientoCorregido(_) => MovimientoCorregido::TIPO,
            DatosEvento::TasaRegistrada(_) => TasaRegistrada::TIPO,
            DatosEvento::TasaEliminada(_) => TasaEliminada::TIPO,
            DatosEvento::MonedaBaseCambiada(_) => MonedaBaseCambiada::TIPO,
            DatosEvento::MonedaCreada(_) => MonedaCreada::TIPO,
            DatosEvento::GastoDeGrupoAplicado(_) => GastoDeGrupoAplicado::TIPO,
        }
    }

    /// Devuelve la cuenta asociada al evento cuando aplica.
    ///
    /// Una CategoriaCreada no pertenece a una cuenta específica,
    /// por lo que devuelve None.
    pub fn cuenta_id(&self) -> Option<&str> {
        match self {
            DatosEvento::CuentaCreada(evento) => Some(&evento.cuenta_id),
            DatosEvento::CategoriaCreada(_)
            | DatosEvento::CategoriaRenombrada(_)
            | DatosEvento::CategoriaArchivada(_)
            | DatosEvento::CategoriaEliminada(_) => None,
            DatosEvento::PresupuestoDefinido(_) | DatosEvento::PresupuestoQuitado(_) => None,
            DatosEvento::MovimientoRegistrado(evento) => Some(&evento.cuenta_id),
            DatosEvento::MovimientoCorregido(evento) => Some(&evento.cuenta_id),
            DatosEvento::TasaRegistrada(_)
            | DatosEvento::TasaEliminada(_)
            | DatosEvento::MonedaBaseCambiada(_)
            | DatosEvento::MonedaCreada(_) => None,
            DatosEvento::GastoDeGrupoAplicado(evento) => Some(&evento.cuenta_id),
        }
    }

    /// Entrega 7 — id del cambio del servidor que originó el evento,
    /// cuando aplica (hoy, solo `GastoDeGrupoAplicado`). El almacén lo usa
    /// como segunda línea de defensa de INV-13/INV-15 (índice único
    /// aparte del `id` propio del evento).
    pub fn origen_id(&self) -> Option<&str> {
        match self {
            DatosEvento::GastoDeGrupoAplicado(evento) => Some(&evento.origen_id),
            _ => None,
        }
    }
}

/// Evento completo almacenado en el libro local.
///
/// Combina los datos específicos de CuentaCreada con los
/// metadatos necesarios para identificar cuándo y dónde
/// se produjo el evento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventoLibro {
    pub id: String,
    pub momento: String,
    pub dispositivo_origen: String,
    pub datos: DatosEvento,
}

/// Una parte de un gasto de grupo que todavía no se pudo convertir en
/// [`EventoLibro`] porque su grupo no tiene cuenta elegida (ver
/// `cuenta_por_grupo`). No se pierde: queda aquí hasta que
/// `ElegirCuentaDeGrupo` la resuelva.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendienteDeAplicar {
    /// Id del cambio del servidor que la originó (ver `GET /cambios`).
    pub origen_id: String,
    pub grupo_id: String,
    /// JSON tal como llegó del servidor; `AplicarCambios`/
    /// `ElegirCuentaDeGrupo` lo interpretan al convertirlo en evento.
    pub datos: String,
    pub llegada: String,
}

/// Agrupa todo lo que [`AlmacenEventos::aplicar_lote_de_cambios`] debe
/// dejar guardado (o nada, si algo falla) en una sola operación atómica.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoteDeCambios {
    /// Eventos ya resueltos (su grupo ya tenía cuenta elegida).
    pub eventos_nuevos: Vec<EventoLibro>,
    /// Partes nuevas que todavía no tienen cuenta elegida.
    pub pendientes_nuevos: Vec<PendienteDeAplicar>,
    /// `origen_id` de los pendientes que este lote resuelve (porque pasan
    /// a `eventos_nuevos`, o porque el usuario eligió cuenta): se borran
    /// de "pendientes".
    pub ids_pendientes_resueltos: Vec<String>,
    /// Elecciones locales de cuenta que se guardan en la misma transacción.
    pub cuentas_por_grupo_actualizadas: Vec<CuentaDeGrupo>,
    /// Cursor de `GET /cambios` después de este lote.
    pub nuevo_cursor: i64,
    /// Momento de esta sincronización exitosa.
    /// Si es `None`, conserva la fecha de la última sincronización.
    pub sincronizado_en: Option<String>,
}

/// Cuenta personal elegida para aplicar partes de un grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuentaDeGrupo {
    pub grupo_id: String,
    pub cuenta_id: String,
}

/// Resultado de importar un lote de eventos de otro dispositivo
/// (Entrega 8 — ver `AlmacenEventos::importar_eventos`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InformeImportacion {
    /// Eventos que no existían localmente y se guardaron.
    pub nuevos: u32,
    /// Eventos con el mismo id y el mismo contenido que uno ya guardado:
    /// no se duplican, pero no es un error (INV-13).
    pub existentes: u32,
    /// Eventos con el mismo id que uno ya guardado, pero con contenido
    /// distinto: no se guardan. El resto del lote sí se aplica.
    pub rechazados: Vec<EventoRechazado>,
}

/// Un evento que no se pudo importar porque su id ya existía con otro
/// contenido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventoRechazado {
    pub id: String,
    pub motivo: String,
}

/// Puerto utilizado por la capa de aplicación para
/// almacenar y consultar los eventos del libro.
///
/// La aplicación depende de este contrato y no conoce
/// si los eventos se guardan en memoria, SQLite u otra
/// implementación concreta.
pub trait AlmacenEventos {
    /// Tipo de error definido por cada implementación
    /// concreta del almacén.
    type Error;

    /// Guarda un evento en el libro.
    fn guardar(&mut self, evento: EventoLibro) -> Result<(), Self::Error>;

    /// Recupera los eventos almacenados, en un orden determinista: momento
    /// de registro, luego dispositivo de origen, luego id (Entrega 8 —
    /// `secuencia`/orden de inserción local ya no sirve porque cada
    /// dispositivo tiene la suya). Dos dispositivos con los mismos eventos
    /// obtienen siempre el mismo orden, sin importar en qué orden
    /// sincronizaron o insertaron. Los casos de uso que reconstruyen el
    /// estado actual (saldos, tasa vigente, moneda base, ajustes) dependen
    /// de este orden para dar el mismo resultado en cualquier dispositivo.
    fn listar(&self) -> Result<Vec<EventoLibro>, Self::Error>;

    /// Importa un lote de eventos de otro dispositivo en una sola
    /// operación: lo que ya existe con el mismo contenido se reconoce sin
    /// duplicar (INV-13), lo que no existía se guarda, y lo que tiene el
    /// mismo id con otro contenido se rechaza sin afectar al resto del
    /// lote. Quien llama (`ImportarLibro`) ya validó el archivo completo
    /// antes de llegar aquí; esta operación no decide si el archivo en su
    /// conjunto es válido, solo cómo fusionar sus eventos con el libro
    /// local.
    fn importar_eventos(
        &mut self,
        eventos: Vec<EventoLibro>,
    ) -> Result<InformeImportacion, Self::Error>;

    /// Aplica todo el lote en una sola operación atómica: si algo falla,
    /// no se guarda ningún evento ni pendiente de este lote, y el cursor
    /// no avanza. Insertar un evento o un pendiente cuyo `origen_id` ya se
    /// había aplicado antes no falla ni lo duplica (INV-13): el mismo
    /// lote puede reintentarse sin riesgo.
    fn aplicar_lote_de_cambios(&mut self, lote: LoteDeCambios) -> Result<(), Self::Error>;

    /// Cursor de sincronización actual (0 si nunca se sincronizó).
    fn cursor_sincronizacion(&self) -> Result<i64, Self::Error>;

    /// Pendientes de aplicar, en el orden en que llegaron.
    fn listar_pendientes(&self) -> Result<Vec<PendienteDeAplicar>, Self::Error>;

    /// Cuenta personal elegida para el grupo, si existe.
    fn cuenta_de_grupo(&self, grupo_id: &str) -> Result<Option<String>, Self::Error>;

    /// Categoría local asignada a un grupo, si existe.
    /// None significa que se usa "Otros gastos" por defecto.
    fn categoria_de_grupo(&self, grupo_id: &str) -> Result<Option<String>, Self::Error>;
}
