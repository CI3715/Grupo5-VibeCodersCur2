//! Comandos Tauri de la sesión (Entrega 5): `registrar_usuario`,
//! `iniciar_sesion`, `cerrar_sesion` y `estado_sesion`.
//!
//! Son asíncronos para no bloquear la ventana mientras se espera al servidor.
//! Los errores llegan a la interfaz como `{ campo?, mensaje }` o como
//! `{ sin_conexion: true }`, sin trazas técnicas.

use std::fmt::Debug;

use aplicacion::casos_uso::{
    CerrarSesion, ConsultarEstadoSesion, ErrorSesion, EstadoSesion, IniciarSesion, RegistrarUsuario,
};
use aplicacion::puertos::{
    AlmacenSesion, ClienteSocial, ErrorClienteSocial, Reloj, SolicitudRegistroUsuario,
    UsuarioSocial,
};
use serde::Serialize;
use tauri::State;

use crate::composicion::ServiciosSesion;

const ERROR_SERVIDOR: &str =
    "El servidor no pudo atender la solicitud. Intenta de nuevo más tarde.";
const ERROR_GUARDAR_SESION: &str =
    "No se pudo guardar la sesión en el almacén seguro de este dispositivo.";
const ERROR_CERRAR_SESION: &str = "No se pudo cerrar la sesión. Intenta de nuevo.";

#[derive(Debug, Serialize, PartialEq)]
pub struct UsuarioDto {
    pub id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub fecha_alta: String,
}

impl From<UsuarioSocial> for UsuarioDto {
    fn from(u: UsuarioSocial) -> Self {
        Self {
            id: u.id,
            nombre_usuario: u.nombre_usuario,
            nombre_visible: u.nombre_visible,
            correo: u.correo,
            fecha_alta: u.fecha_alta,
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct InicioSesionDto {
    pub nombre_visible: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct EstadoSesionDto {
    pub activa: bool,
    pub usuario: Option<UsuarioDto>,
    /// true una sola vez, al detectar que la sesión recordada venció: la
    /// interfaz muestra "Tu sesión venció, inicia sesión de nuevo".
    pub vencida: bool,
}

impl From<EstadoSesion> for EstadoSesionDto {
    fn from(e: EstadoSesion) -> Self {
        Self {
            activa: e.activa,
            usuario: e.usuario.map(UsuarioDto::from),
            vencida: e.vencida,
        }
    }
}

/// `{ campo?, mensaje }`, `{ sin_conexion: true }` o `{ sin_sesion: true }`.
#[derive(Debug, Serialize, PartialEq)]
#[serde(untagged)]
pub enum ErrorSesionDto {
    Mensaje {
        #[serde(skip_serializing_if = "Option::is_none")]
        campo: Option<String>,
        mensaje: String,
    },
    SinConexion {
        sin_conexion: bool,
    },
    /// Lo compartido exige sesión: no hay, venció o el servidor rechazó el
    /// token. La interfaz invita a iniciar sesión.
    SinSesion {
        sin_sesion: bool,
    },
}

impl ErrorSesionDto {
    pub(crate) fn mensaje(mensaje: &str) -> Self {
        Self::Mensaje {
            campo: None,
            mensaje: mensaje.to_string(),
        }
    }

    /// Error inesperado: el detalle va al log y la interfaz recibe un mensaje claro.
    pub(crate) fn general(detalle: impl Debug, mensaje: &str) -> Self {
        log::error!("{detalle:?}");
        Self::mensaje(mensaje)
    }
}

/// Los mensajes de 400/401/409 ya vienen en español desde el servidor (por
/// ejemplo, "Correo o contraseña incorrectos."), así que se pasan tal cual.
impl From<ErrorClienteSocial> for ErrorSesionDto {
    fn from(error: ErrorClienteSocial) -> Self {
        match error {
            ErrorClienteSocial::SinConexion => Self::SinConexion { sin_conexion: true },
            ErrorClienteSocial::Rechazada { mensaje, campo, .. } => {
                Self::Mensaje { campo, mensaje }
            }
            ErrorClienteSocial::Inesperada(detalle) => Self::general(detalle, ERROR_SERVIDOR),
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn registrar_usuario(
    sesion: State<'_, ServiciosSesion>,
    nombre_usuario: String,
    nombre_visible: String,
    correo: String,
    contrasena: String,
) -> Result<UsuarioDto, ErrorSesionDto> {
    registrar_con(
        &sesion.cliente,
        SolicitudRegistroUsuario {
            nombre_usuario,
            nombre_visible,
            correo,
            contrasena,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn iniciar_sesion(
    sesion: State<'_, ServiciosSesion>,
    correo: String,
    contrasena: String,
) -> Result<InicioSesionDto, ErrorSesionDto> {
    iniciar_con(&sesion.cliente, &sesion.almacen, &correo, &contrasena).await
}

#[tauri::command]
pub async fn cerrar_sesion(sesion: State<'_, ServiciosSesion>) -> Result<(), ErrorSesionDto> {
    cerrar_con(&sesion.almacen)
}

/// Se llama al abrir la app: dice si hay una sesión recordada, si venció o si
/// no hay ninguna.
#[tauri::command]
pub async fn estado_sesion(
    sesion: State<'_, ServiciosSesion>,
) -> Result<EstadoSesionDto, ErrorSesionDto> {
    Ok(estado_con(&sesion.cliente, &sesion.almacen, &sesion.reloj).await)
}

async fn registrar_con<C: ClienteSocial>(
    cliente: &C,
    solicitud: SolicitudRegistroUsuario,
) -> Result<UsuarioDto, ErrorSesionDto> {
    Ok(RegistrarUsuario::nuevo(cliente)
        .ejecutar(solicitud)
        .await?
        .into())
}

async fn iniciar_con<C: ClienteSocial, A: AlmacenSesion>(
    cliente: &C,
    almacen: &A,
    correo: &str,
    contrasena: &str,
) -> Result<InicioSesionDto, ErrorSesionDto> {
    let usuario = IniciarSesion::nuevo(cliente, almacen)
        .ejecutar(correo, contrasena)
        .await
        .map_err(|error| match error {
            ErrorSesion::Cliente(e) => e.into(),
            ErrorSesion::Almacen(e) => ErrorSesionDto::general(e, ERROR_GUARDAR_SESION),
        })?;
    Ok(InicioSesionDto {
        nombre_visible: usuario.nombre_visible,
    })
}

fn cerrar_con<A: AlmacenSesion>(almacen: &A) -> Result<(), ErrorSesionDto> {
    CerrarSesion::nuevo(almacen)
        .ejecutar()
        .map_err(|e| ErrorSesionDto::general(e, ERROR_CERRAR_SESION))
}

/// Nunca falla: si el almacén de secretos no está disponible, la app sigue
/// funcionando sin sesión (nada personal depende de ella).
async fn estado_con<C: ClienteSocial, A: AlmacenSesion, R: Reloj>(
    cliente: &C,
    almacen: &A,
    reloj: &R,
) -> EstadoSesionDto {
    match ConsultarEstadoSesion::nuevo(cliente, almacen, reloj)
        .ejecutar()
        .await
    {
        Ok(estado) => estado.into(),
        Err(error) => {
            log::error!("No se pudo revisar la sesión: {error:?}");
            EstadoSesionDto {
                activa: false,
                usuario: None,
                vencida: false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aplicacion::fakes::{AlmacenSesionMemoria, ClienteSocialFalso, RelojFalso};

    const AHORA: &str = "2026-11-08T12:00:00Z";
    const VENCE: &str = "2026-11-08T12:01:00Z";

    fn esperar<F: std::future::Future>(futuro: F) -> F::Output {
        tauri::async_runtime::block_on(futuro)
    }

    fn solicitud(contrasena: &str) -> SolicitudRegistroUsuario {
        SolicitudRegistroUsuario {
            nombre_usuario: "angel".to_string(),
            nombre_visible: "Angel".to_string(),
            correo: "angel@ejemplo.com".to_string(),
            contrasena: contrasena.to_string(),
        }
    }

    fn json(error: ErrorSesionDto) -> serde_json::Value {
        serde_json::to_value(error).unwrap()
    }

    #[test]
    fn los_errores_tienen_el_formato_del_contrato() {
        assert_eq!(
            json(ErrorClienteSocial::SinConexion.into()),
            serde_json::json!({ "sin_conexion": true })
        );
        assert_eq!(
            json(
                ErrorClienteSocial::Rechazada {
                    estado: 400,
                    codigo: "datos_invalidos".to_string(),
                    mensaje: "La contraseña es muy corta.".to_string(),
                    campo: Some("contrasena".to_string()),
                }
                .into()
            ),
            serde_json::json!({ "campo": "contrasena", "mensaje": "La contraseña es muy corta." })
        );
        assert_eq!(
            json(ErrorClienteSocial::Inesperada("HTTP 500".to_string()).into()),
            serde_json::json!({ "mensaje": ERROR_SERVIDOR })
        );
    }

    #[test]
    fn registrar_e_iniciar_sesion_devuelven_el_nombre_visible() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = AlmacenSesionMemoria::nuevo();

        let usuario = esperar(registrar_con(&cliente, solicitud("contrasena-larga"))).unwrap();
        let inicio = esperar(iniciar_con(
            &cliente,
            &almacen,
            "ANGEL@ejemplo.com",
            "contrasena-larga",
        ))
        .unwrap();

        assert_eq!(usuario.nombre_usuario, "angel");
        assert_eq!(
            inicio,
            InicioSesionDto {
                nombre_visible: "Angel".to_string()
            }
        );
    }

    #[test]
    fn credenciales_incorrectas_dan_el_mensaje_sin_campo() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = AlmacenSesionMemoria::nuevo();

        let error = esperar(iniciar_con(&cliente, &almacen, "nadie@ejemplo.com", "x")).unwrap_err();

        assert_eq!(
            json(error),
            serde_json::json!({ "mensaje": "Correo o contraseña incorrectos." })
        );
    }

    #[test]
    fn sin_servidor_registro_e_inicio_dicen_sin_conexion() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        cliente.apagar(true);
        let almacen = AlmacenSesionMemoria::nuevo();
        let sin_conexion = ErrorSesionDto::SinConexion { sin_conexion: true };

        assert_eq!(
            esperar(registrar_con(&cliente, solicitud("contrasena-larga"))).unwrap_err(),
            sin_conexion
        );
        assert_eq!(
            esperar(iniciar_con(
                &cliente,
                &almacen,
                "angel@ejemplo.com",
                "contrasena-larga"
            ))
            .unwrap_err(),
            sin_conexion
        );
    }

    #[test]
    fn el_estado_recuerda_vence_y_se_cierra() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = AlmacenSesionMemoria::nuevo();
        esperar(registrar_con(&cliente, solicitud("contrasena-larga"))).unwrap();
        esperar(iniciar_con(
            &cliente,
            &almacen,
            "angel@ejemplo.com",
            "contrasena-larga",
        ))
        .unwrap();

        let recordada = esperar(estado_con(&cliente, &almacen, &RelojFalso::nuevo(AHORA)));
        assert!(recordada.activa);
        assert_eq!(recordada.usuario.unwrap().nombre_visible, "Angel");

        let vencida = esperar(estado_con(&cliente, &almacen, &RelojFalso::nuevo(VENCE)));
        assert!(vencida.vencida && !vencida.activa);

        esperar(iniciar_con(
            &cliente,
            &almacen,
            "angel@ejemplo.com",
            "contrasena-larga",
        ))
        .unwrap();
        cerrar_con(&almacen).unwrap();
        let cerrada = esperar(estado_con(&cliente, &almacen, &RelojFalso::nuevo(AHORA)));
        assert!(!cerrada.activa && !cerrada.vencida);
    }

    #[test]
    fn sin_almacen_de_secretos_la_app_sigue_sin_sesion() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = AlmacenSesionMemoria::nuevo();
        almacen.deshabilitar();
        esperar(registrar_con(&cliente, solicitud("contrasena-larga"))).unwrap();

        let error = esperar(iniciar_con(
            &cliente,
            &almacen,
            "angel@ejemplo.com",
            "contrasena-larga",
        ))
        .unwrap_err();
        let estado = esperar(estado_con(&cliente, &almacen, &RelojFalso::nuevo(AHORA)));

        assert_eq!(error, ErrorSesionDto::mensaje(ERROR_GUARDAR_SESION));
        assert!(!estado.activa && !estado.vencida);
    }
}
