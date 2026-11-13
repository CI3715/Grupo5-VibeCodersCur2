//! Casos de uso de la sesión con el servidor (Entrega 5).
//!
//! Nada de lo personal (cuentas, movimientos, tasas, patrimonio) depende de
//! estos casos de uso: si el servidor está apagado, solo registrarse e iniciar
//! sesión fallan.

use chrono::DateTime;

use crate::puertos::{
    AlmacenSesion, ClienteSocial, ErrorClienteSocial, Reloj, SesionGuardada,
    SolicitudRegistroUsuario, UsuarioSocial,
};

/// Error de un caso de uso de sesión.
#[derive(Debug)]
pub enum ErrorSesion<E> {
    /// El servidor no respondió o rechazó la petición.
    Cliente(ErrorClienteSocial),
    /// No se pudo usar el almacén de secretos del sistema.
    Almacen(E),
}

/// Estado de la sesión al abrir la app o al consultarlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoSesion {
    pub activa: bool,
    pub usuario: Option<UsuarioSocial>,
    /// true si había una sesión guardada pero su token ya no sirve.
    pub vencida: bool,
}

/// Crea la cuenta en el servidor. No inicia sesión.
pub struct RegistrarUsuario<'a, C: ClienteSocial> {
    cliente: &'a C,
}

impl<'a, C: ClienteSocial> RegistrarUsuario<'a, C> {
    pub fn nuevo(cliente: &'a C) -> Self {
        Self { cliente }
    }

    pub async fn ejecutar(
        &self,
        solicitud: SolicitudRegistroUsuario,
    ) -> Result<UsuarioSocial, ErrorClienteSocial> {
        self.cliente.registrar_usuario(&solicitud).await
    }
}

/// Pide el token, obtiene el perfil y guarda la sesión en el almacén de secretos.
pub struct IniciarSesion<'a, C: ClienteSocial, A: AlmacenSesion> {
    cliente: &'a C,
    almacen: &'a A,
}

impl<'a, C: ClienteSocial, A: AlmacenSesion> IniciarSesion<'a, C, A> {
    pub fn nuevo(cliente: &'a C, almacen: &'a A) -> Self {
        Self { cliente, almacen }
    }

    pub async fn ejecutar(
        &self,
        correo: &str,
        contrasena: &str,
    ) -> Result<UsuarioSocial, ErrorSesion<A::Error>> {
        let emitida = self
            .cliente
            .iniciar_sesion(correo, contrasena)
            .await
            .map_err(ErrorSesion::Cliente)?;

        // POST /sesiones solo devuelve el token; el nombre visible sale del perfil.
        let usuario = self
            .cliente
            .obtener_perfil(&emitida.token)
            .await
            .map_err(ErrorSesion::Cliente)?;

        self.almacen
            .guardar(&SesionGuardada {
                token: emitida.token,
                vence_en: emitida.vence_en,
                usuario: usuario.clone(),
            })
            .map_err(ErrorSesion::Almacen)?;

        Ok(usuario)
    }
}

/// Olvida la sesión en este dispositivo. El token es un JWT sin estado en el
/// servidor, así que no hace falta avisarle: basta con borrarlo.
pub struct CerrarSesion<'a, A: AlmacenSesion> {
    almacen: &'a A,
}

impl<'a, A: AlmacenSesion> CerrarSesion<'a, A> {
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    pub fn ejecutar(&self) -> Result<(), A::Error> {
        self.almacen.borrar()
    }
}

/// Revisa la sesión guardada: recordada, vencida o inexistente.
///
/// 1. Sin sesión guardada: inactiva.
/// 2. Token con `vence_en` ya pasado: vencida (se borra, no se consulta la red).
/// 3. Si no, se confirma con GET /usuarios/yo: 200 refresca el perfil, 401
///    la marca vencida (token alterado o vencido según el servidor) y sin
///    conexión se confía en la sesión guardada.
pub struct ConsultarEstadoSesion<'a, C: ClienteSocial, A: AlmacenSesion, R: Reloj> {
    cliente: &'a C,
    almacen: &'a A,
    reloj: &'a R,
}

impl<'a, C: ClienteSocial, A: AlmacenSesion, R: Reloj> ConsultarEstadoSesion<'a, C, A, R> {
    pub fn nuevo(cliente: &'a C, almacen: &'a A, reloj: &'a R) -> Self {
        Self {
            cliente,
            almacen,
            reloj,
        }
    }

    pub async fn ejecutar(&self) -> Result<EstadoSesion, ErrorSesion<A::Error>> {
        let Some(sesion) = self.almacen.leer().map_err(ErrorSesion::Almacen)? else {
            return Ok(EstadoSesion {
                activa: false,
                usuario: None,
                vencida: false,
            });
        };

        if ya_vencio(&sesion.vence_en, &self.reloj.ahora()) {
            return self.marcar_vencida();
        }

        match self.cliente.obtener_perfil(&sesion.token).await {
            Ok(usuario) => {
                if usuario != sesion.usuario {
                    self.almacen
                        .guardar(&SesionGuardada {
                            usuario: usuario.clone(),
                            ..sesion
                        })
                        .map_err(ErrorSesion::Almacen)?;
                }
                Ok(EstadoSesion {
                    activa: true,
                    usuario: Some(usuario),
                    vencida: false,
                })
            }
            Err(error) if error.es_no_autorizado() => self.marcar_vencida(),
            // Servidor apagado o con problemas: la sesión sigue siendo válida
            // hasta su vencimiento, y la app no depende de él.
            Err(_) => Ok(EstadoSesion {
                activa: true,
                usuario: Some(sesion.usuario),
                vencida: false,
            }),
        }
    }

    fn marcar_vencida(&self) -> Result<EstadoSesion, ErrorSesion<A::Error>> {
        self.almacen.borrar().map_err(ErrorSesion::Almacen)?;
        Ok(EstadoSesion {
            activa: false,
            usuario: None,
            vencida: true,
        })
    }
}

/// Token para llamar a las rutas protegidas: `None` si no hay sesión o si ya
/// venció (en ese caso se borra, igual que al revisar el estado).
pub struct ObtenerTokenVigente<'a, A: AlmacenSesion, R: Reloj> {
    almacen: &'a A,
    reloj: &'a R,
}

impl<'a, A: AlmacenSesion, R: Reloj> ObtenerTokenVigente<'a, A, R> {
    pub fn nuevo(almacen: &'a A, reloj: &'a R) -> Self {
        Self { almacen, reloj }
    }

    pub fn ejecutar(&self) -> Result<Option<String>, A::Error> {
        let Some(sesion) = self.almacen.leer()? else {
            return Ok(None);
        };
        if ya_vencio(&sesion.vence_en, &self.reloj.ahora()) {
            self.almacen.borrar()?;
            return Ok(None);
        }
        Ok(Some(sesion.token))
    }
}

/// Un `vence_en` que no se puede leer se trata como vencido: mejor pedir
/// iniciar sesión de nuevo que usar un token dudoso.
fn ya_vencio(vence_en: &str, ahora: &str) -> bool {
    match (
        DateTime::parse_from_rfc3339(vence_en),
        DateTime::parse_from_rfc3339(ahora),
    ) {
        (Ok(vence), Ok(ahora)) => ahora >= vence,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use super::*;
    use crate::fakes::{AlmacenSesionMemoria, ClienteSocialFalso, RelojFalso};

    const AHORA: &str = "2026-11-08T12:00:00Z";
    const VENCE: &str = "2026-11-08T12:01:00Z";

    /// Los fakes responden al instante, así que basta con un solo `poll`.
    fn esperar<F: Future>(futuro: F) -> F::Output {
        match pin!(futuro).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(valor) => valor,
            Poll::Pending => panic!("los fakes no deberían quedar pendientes"),
        }
    }

    fn solicitud(nombre_usuario: &str, correo: &str, contrasena: &str) -> SolicitudRegistroUsuario {
        SolicitudRegistroUsuario {
            nombre_usuario: nombre_usuario.to_string(),
            nombre_visible: "Angel".to_string(),
            correo: correo.to_string(),
            contrasena: contrasena.to_string(),
        }
    }

    fn cliente_con_usuario() -> ClienteSocialFalso {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        esperar(RegistrarUsuario::nuevo(&cliente).ejecutar(solicitud(
            "angel",
            "angel@ejemplo.com",
            "contrasena-larga",
        )))
        .unwrap();
        cliente
    }

    #[test]
    fn registrar_devuelve_el_usuario_y_no_abre_sesion() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let usuario = esperar(RegistrarUsuario::nuevo(&cliente).ejecutar(solicitud(
            "angel",
            "Angel@Ejemplo.com",
            "contrasena-larga",
        )))
        .unwrap();

        assert_eq!(usuario.nombre_usuario, "angel");
        assert_eq!(usuario.correo, "angel@ejemplo.com");
    }

    #[test]
    fn registrar_propaga_el_rechazo_con_su_campo() {
        let cliente = cliente_con_usuario();
        let error = esperar(RegistrarUsuario::nuevo(&cliente).ejecutar(solicitud(
            "otro",
            "ANGEL@ejemplo.com",
            "contrasena-larga",
        )))
        .unwrap_err();

        assert!(matches!(
            error,
            ErrorClienteSocial::Rechazada { estado: 409, campo: Some(ref c), .. } if c == "correo"
        ));
    }

    #[test]
    fn iniciar_sesion_guarda_token_vencimiento_y_perfil() {
        let cliente = cliente_con_usuario();
        let almacen = AlmacenSesionMemoria::nuevo();

        let usuario = esperar(
            IniciarSesion::nuevo(&cliente, &almacen)
                .ejecutar("angel@ejemplo.com", "contrasena-larga"),
        )
        .unwrap();

        assert_eq!(usuario.nombre_visible, "Angel");
        let guardada = almacen.leer().unwrap().unwrap();
        assert_eq!(guardada.token, "token-usuario-1");
        assert_eq!(guardada.vence_en, VENCE);
        assert_eq!(guardada.usuario, usuario);
    }

    #[test]
    fn credenciales_incorrectas_no_guardan_nada() {
        let cliente = cliente_con_usuario();
        let almacen = AlmacenSesionMemoria::nuevo();

        let error = esperar(
            IniciarSesion::nuevo(&cliente, &almacen).ejecutar("angel@ejemplo.com", "equivocada!!"),
        )
        .unwrap_err();

        assert!(matches!(error, ErrorSesion::Cliente(ref e) if e.es_no_autorizado()));
        assert_eq!(almacen.leer().unwrap(), None);
    }

    #[test]
    fn sin_servidor_iniciar_sesion_dice_sin_conexion() {
        let cliente = cliente_con_usuario();
        cliente.apagar(true);
        let almacen = AlmacenSesionMemoria::nuevo();

        let error = esperar(
            IniciarSesion::nuevo(&cliente, &almacen)
                .ejecutar("angel@ejemplo.com", "contrasena-larga"),
        )
        .unwrap_err();

        assert!(matches!(
            error,
            ErrorSesion::Cliente(ErrorClienteSocial::SinConexion)
        ));
    }

    #[test]
    fn sin_almacen_de_secretos_el_inicio_de_sesion_falla() {
        let cliente = cliente_con_usuario();
        let almacen = AlmacenSesionMemoria::nuevo();
        almacen.deshabilitar();

        let error = esperar(
            IniciarSesion::nuevo(&cliente, &almacen)
                .ejecutar("angel@ejemplo.com", "contrasena-larga"),
        )
        .unwrap_err();

        assert!(matches!(error, ErrorSesion::Almacen(_)));
    }

    #[test]
    fn cerrar_sesion_borra_el_token() {
        let cliente = cliente_con_usuario();
        let almacen = AlmacenSesionMemoria::nuevo();
        esperar(
            IniciarSesion::nuevo(&cliente, &almacen)
                .ejecutar("angel@ejemplo.com", "contrasena-larga"),
        )
        .unwrap();

        CerrarSesion::nuevo(&almacen).ejecutar().unwrap();

        assert_eq!(almacen.leer().unwrap(), None);
    }

    fn estado(
        cliente: &ClienteSocialFalso,
        almacen: &AlmacenSesionMemoria,
        ahora: &str,
    ) -> EstadoSesion {
        let reloj = RelojFalso::nuevo(ahora);
        esperar(ConsultarEstadoSesion::nuevo(cliente, almacen, &reloj).ejecutar()).unwrap()
    }

    fn con_sesion_iniciada() -> (ClienteSocialFalso, AlmacenSesionMemoria) {
        let cliente = cliente_con_usuario();
        let almacen = AlmacenSesionMemoria::nuevo();
        esperar(
            IniciarSesion::nuevo(&cliente, &almacen)
                .ejecutar("angel@ejemplo.com", "contrasena-larga"),
        )
        .unwrap();
        (cliente, almacen)
    }

    #[test]
    fn sin_sesion_guardada_el_estado_es_inactivo() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = AlmacenSesionMemoria::nuevo();

        assert_eq!(
            estado(&cliente, &almacen, AHORA),
            EstadoSesion {
                activa: false,
                usuario: None,
                vencida: false
            }
        );
    }

    #[test]
    fn la_sesion_se_recuerda_al_reabrir() {
        let (cliente, almacen) = con_sesion_iniciada();

        let actual = estado(&cliente, &almacen, AHORA);

        assert!(actual.activa);
        assert!(!actual.vencida);
        assert_eq!(actual.usuario.unwrap().nombre_visible, "Angel");
    }

    #[test]
    fn pasado_el_vencimiento_la_sesion_vence_y_se_borra() {
        let (cliente, almacen) = con_sesion_iniciada();

        let actual = estado(&cliente, &almacen, VENCE);

        assert_eq!(
            actual,
            EstadoSesion {
                activa: false,
                usuario: None,
                vencida: true
            }
        );
        assert_eq!(almacen.leer().unwrap(), None);
        // La siguiente consulta ya no la reporta como vencida otra vez.
        assert!(!estado(&cliente, &almacen, VENCE).vencida);
    }

    #[test]
    fn si_el_servidor_rechaza_el_token_la_sesion_vence() {
        let (cliente, almacen) = con_sesion_iniciada();
        cliente.invalidar_tokens();

        let actual = estado(&cliente, &almacen, AHORA);

        assert!(actual.vencida);
        assert!(!actual.activa);
        assert_eq!(almacen.leer().unwrap(), None);
    }

    #[test]
    fn con_el_servidor_apagado_la_sesion_sigue_activa() {
        let (cliente, almacen) = con_sesion_iniciada();
        cliente.apagar(true);

        let actual = estado(&cliente, &almacen, AHORA);

        assert!(actual.activa);
        assert_eq!(actual.usuario.unwrap().nombre_visible, "Angel");
    }

    #[test]
    fn el_token_vigente_solo_existe_con_sesion_no_vencida() {
        let (_, almacen) = con_sesion_iniciada();

        let ahora = RelojFalso::nuevo(AHORA);
        assert_eq!(
            ObtenerTokenVigente::nuevo(&almacen, &ahora)
                .ejecutar()
                .unwrap(),
            Some("token-usuario-1".to_string())
        );

        let despues = RelojFalso::nuevo(VENCE);
        assert_eq!(
            ObtenerTokenVigente::nuevo(&almacen, &despues)
                .ejecutar()
                .unwrap(),
            None
        );
        assert_eq!(almacen.leer().unwrap(), None, "el token vencido se borra");
    }

    #[test]
    fn un_vencimiento_ilegible_cuenta_como_vencido() {
        assert!(ya_vencio("no-es-fecha", AHORA));
        assert!(!ya_vencio(VENCE, AHORA));
        assert!(ya_vencio(AHORA, AHORA));
    }

    #[test]
    fn el_debug_nunca_muestra_contrasena_ni_token() {
        let texto = format!(
            "{:?} {:?}",
            solicitud("angel", "a@b.com", "mi-clave-secreta"),
            SesionGuardada {
                token: "token-secreto".to_string(),
                vence_en: VENCE.to_string(),
                usuario: UsuarioSocial {
                    id: "1".to_string(),
                    nombre_usuario: "angel".to_string(),
                    nombre_visible: "Angel".to_string(),
                    correo: "a@b.com".to_string(),
                    fecha_alta: AHORA.to_string(),
                },
            }
        );

        assert!(!texto.contains("mi-clave-secreta"));
        assert!(!texto.contains("token-secreto"));
    }
}
