//! Comandos Tauri de lo compartido (Entrega 6): amistades, grupos y gastos de
//! grupo, más `previsualizar_division`.
//!
//! Todo lo compartido vive en el servidor y exige sesión: cada comando toma el
//! token guardado y llama por `ClienteSocial`. La app no interpreta esas
//! respuestas: las entrega tal cual a la interfaz, porque el servidor decide
//! (autorización, división definitiva, balances). Lo personal no pasa por aquí
//! y sigue funcionando sin conexión.
//!
//! Errores: `{ campo?, mensaje }`, `{ sin_conexion: true }` o
//! `{ sin_sesion: true }` (sin sesión, vencida o token rechazado).

use std::str::FromStr;

use aplicacion::casos_uso::{CerrarSesion, ObtenerTokenVigente};
use aplicacion::puertos::{AlmacenSesion, ClienteSocial, MetodoHttp, PeticionSocial, Reloj};
use division::{Participante, Regla, TipoRegla, dividir};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::State;

use super::sesion::ErrorSesionDto;
use crate::composicion::ServiciosSesion;

const ERROR_LEER_SESION: &str = "No se pudo leer la sesión guardada en este dispositivo.";

// ---------------------------------------------------------------------------
// Rutas del servidor, tal como las publican servidor/openapi.yaml y
// servidor/src/routes/mod.rs. Si cambian, se ajustan solo aquí.
// ---------------------------------------------------------------------------

fn ruta_buscar_usuario(nombre_usuario: &str) -> String {
    format!("/usuarios?usuario={}", codificar(nombre_usuario))
}
const RUTA_AMISTADES: &str = "/amistades";
fn ruta_amistad(amistad_id: &str) -> String {
    format!("/amistades/{}", codificar(amistad_id))
}
fn ruta_respuesta_amistad(amistad_id: &str) -> String {
    format!("/amistades/{}/respuesta", codificar(amistad_id))
}
const RUTA_GRUPOS: &str = "/grupos";
fn ruta_grupo(grupo_id: &str) -> String {
    format!("/grupos/{}", codificar(grupo_id))
}
fn ruta_miembros_grupo(grupo_id: &str) -> String {
    format!("/grupos/{}/miembros", codificar(grupo_id))
}
fn ruta_respuesta_invitacion_grupo(grupo_id: &str) -> String {
    format!("/grupos/{}/miembros/yo/respuesta", codificar(grupo_id))
}
fn ruta_gastos_grupo(grupo_id: &str) -> String {
    format!("/grupos/{}/gastos", codificar(grupo_id))
}

/// Codifica un segmento o valor de la URL: un id o un nombre nunca puede
/// cambiar la ruta (por ejemplo, con "/" o "?").
fn codificar(texto: &str) -> String {
    texto
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            otro => format!("%{otro:02X}"),
        })
        .collect()
}

fn peticion(metodo: MetodoHttp, ruta: impl Into<String>, cuerpo: Option<Value>) -> PeticionSocial {
    PeticionSocial {
        metodo,
        ruta: ruta.into(),
        cuerpo: cuerpo.map(|c| c.to_string()),
    }
}

/// Llama a una ruta protegida con el token vigente.
async fn llamar<C: ClienteSocial, A: AlmacenSesion, R: Reloj>(
    cliente: &C,
    almacen: &A,
    reloj: &R,
    peticion: PeticionSocial,
) -> Result<Value, ErrorSesionDto> {
    let token = ObtenerTokenVigente::nuevo(almacen, reloj)
        .ejecutar()
        .map_err(|e| ErrorSesionDto::general(e, ERROR_LEER_SESION))?
        .ok_or(ErrorSesionDto::SinSesion { sin_sesion: true })?;

    match cliente.llamar_autenticado(&token, &peticion).await {
        Ok(cuerpo) => serde_json::from_str(&cuerpo)
            .map_err(|e| ErrorSesionDto::general(e, "El servidor respondió algo inesperado.")),
        // El servidor ya no acepta el token (vencido o alterado): se olvida la
        // sesión y la interfaz pide iniciarla de nuevo.
        Err(error) if error.es_no_autorizado() => {
            if let Err(e) = CerrarSesion::nuevo(almacen).ejecutar() {
                log::error!("No se pudo borrar la sesión rechazada: {e:?}");
            }
            Err(ErrorSesionDto::SinSesion { sin_sesion: true })
        }
        Err(error) => Err(error.into()),
    }
}

async fn con_sesion(
    sesion: &ServiciosSesion,
    peticion: PeticionSocial,
) -> Result<Value, ErrorSesionDto> {
    llamar(&sesion.cliente, &sesion.almacen, &sesion.reloj, peticion).await
}

// --- Amistades -------------------------------------------------------------

/// Búsqueda por nombre de usuario exacto. El servidor nunca devuelve el correo.
#[tauri::command(rename_all = "snake_case")]
pub async fn buscar_usuario(
    sesion: State<'_, ServiciosSesion>,
    nombre_usuario: String,
) -> Result<Value, ErrorSesionDto> {
    con_sesion(
        &sesion,
        peticion(
            MetodoHttp::Get,
            ruta_buscar_usuario(nombre_usuario.trim()),
            None,
        ),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn invitar_amigo(
    sesion: State<'_, ServiciosSesion>,
    nombre_usuario: String,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = json!({ "nombre_usuario": nombre_usuario.trim() });
    con_sesion(
        &sesion,
        peticion(MetodoHttp::Post, RUTA_AMISTADES, Some(cuerpo)),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn responder_amistad(
    sesion: State<'_, ServiciosSesion>,
    amistad_id: String,
    aceptar: bool,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = json!({ "aceptar": aceptar });
    con_sesion(
        &sesion,
        peticion(
            MetodoHttp::Post,
            ruta_respuesta_amistad(&amistad_id),
            Some(cuerpo),
        ),
    )
    .await
}

/// Amigos e invitaciones enviadas y recibidas.
#[tauri::command]
pub async fn listar_amistades(sesion: State<'_, ServiciosSesion>) -> Result<Value, ErrorSesionDto> {
    con_sesion(&sesion, peticion(MetodoHttp::Get, RUTA_AMISTADES, None)).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn eliminar_amistad(
    sesion: State<'_, ServiciosSesion>,
    amistad_id: String,
) -> Result<Value, ErrorSesionDto> {
    con_sesion(
        &sesion,
        peticion(MetodoHttp::Delete, ruta_amistad(&amistad_id), None),
    )
    .await
}

// --- Grupos ----------------------------------------------------------------

/// Quien lo crea queda como administrador. `moneda` es la del grupo (por
/// ejemplo, "USD"); descripción y fecha de la actividad son opcionales.
#[tauri::command(rename_all = "snake_case")]
pub async fn crear_grupo(
    sesion: State<'_, ServiciosSesion>,
    nombre: String,
    moneda: String,
    descripcion: Option<String>,
    fecha_actividad: Option<String>,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = cuerpo_crear_grupo(&nombre, &moneda, descripcion, fecha_actividad);
    con_sesion(
        &sesion,
        peticion(MetodoHttp::Post, RUTA_GRUPOS, Some(cuerpo)),
    )
    .await
}

/// Los opcionales vacíos no se envían.
fn cuerpo_crear_grupo(
    nombre: &str,
    moneda: &str,
    descripcion: Option<String>,
    fecha_actividad: Option<String>,
) -> Value {
    let sin_vacio = |texto: Option<String>| {
        texto
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    };
    let mut cuerpo = json!({ "nombre": nombre.trim(), "moneda": moneda.trim() });
    if let Some(descripcion) = sin_vacio(descripcion) {
        cuerpo["descripcion"] = json!(descripcion);
    }
    if let Some(fecha) = sin_vacio(fecha_actividad) {
        cuerpo["fecha_actividad"] = json!(fecha);
    }
    cuerpo
}

/// Grupos del usuario e invitaciones pendientes: `{ grupos, invitaciones }`.
#[tauri::command]
pub async fn listar_grupos(sesion: State<'_, ServiciosSesion>) -> Result<Value, ErrorSesionDto> {
    con_sesion(&sesion, peticion(MetodoHttp::Get, RUTA_GRUPOS, None)).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn invitar_a_grupo(
    sesion: State<'_, ServiciosSesion>,
    grupo_id: String,
    nombre_usuario: String,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = json!({ "nombre_usuario": nombre_usuario.trim() });
    con_sesion(
        &sesion,
        peticion(
            MetodoHttp::Post,
            ruta_miembros_grupo(&grupo_id),
            Some(cuerpo),
        ),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn responder_invitacion_grupo(
    sesion: State<'_, ServiciosSesion>,
    grupo_id: String,
    aceptar: bool,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = json!({ "aceptar": aceptar });
    con_sesion(
        &sesion,
        peticion(
            MetodoHttp::Post,
            ruta_respuesta_invitacion_grupo(&grupo_id),
            Some(cuerpo),
        ),
    )
    .await
}

/// `{ grupo, miembros, gastos (con partes), balances }`.
#[tauri::command(rename_all = "snake_case")]
pub async fn ver_grupo(
    sesion: State<'_, ServiciosSesion>,
    grupo_id: String,
) -> Result<Value, ErrorSesionDto> {
    con_sesion(
        &sesion,
        peticion(MetodoHttp::Get, ruta_grupo(&grupo_id), None),
    )
    .await
}

// --- Gastos de grupo y división -------------------------------------------

/// Participante tal como lo envía la interfaz: `valor` es el porcentaje o el
/// monto en texto ("50.00"); en partes iguales no se envía.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ParticipanteDto {
    pub usuario: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valor: Option<String>,
}

/// `{ tipo: "iguales" | "porcentajes" | "montos", participantes }`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReglaDto {
    pub tipo: String,
    pub participantes: Vec<ParticipanteDto>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct ParteDto {
    pub usuario: String,
    pub monto: String,
    /// true si esta parte recibió 0,01 del residuo.
    pub con_residuo: bool,
}

/// Registra el gasto en el servidor. Antes lo divide localmente con el mismo
/// crate que el servidor: un error de la regla (por ejemplo, "Los porcentajes
/// suman 95; faltan 5") se muestra sin viajar a la red. La división que vale
/// es la que devuelve el servidor.
#[tauri::command(rename_all = "snake_case")]
pub async fn registrar_gasto_grupo(
    sesion: State<'_, ServiciosSesion>,
    grupo_id: String,
    concepto: String,
    monto: String,
    fecha: String,
    pagador: String,
    regla: ReglaDto,
) -> Result<Value, ErrorSesionDto> {
    registrar_gasto_con(
        &sesion.cliente,
        &sesion.almacen,
        &sesion.reloj,
        &grupo_id,
        GastoNuevo {
            concepto,
            monto,
            fecha,
            pagador,
            regla,
        },
    )
    .await
}

/// Vista previa local, en vivo, de cuánto le toca a cada uno. No necesita
/// sesión ni conexión.
#[tauri::command(rename_all = "snake_case")]
pub fn previsualizar_division(
    monto: String,
    regla: ReglaDto,
) -> Result<Vec<ParteDto>, ErrorSesionDto> {
    let monto = leer_decimal(&monto)
        .ok_or_else(|| campo("monto", "Escribe un monto válido, por ejemplo 100.00."))?;
    let regla = leer_regla(&regla)?;
    let partes = dividir(monto, &regla).map_err(|e| campo(e.campo(), e.mensaje()))?;
    Ok(partes
        .into_iter()
        .map(|p| ParteDto {
            usuario: p.usuario,
            monto: p.monto.to_string(),
            con_residuo: p.con_residuo,
        })
        .collect())
}

pub(crate) struct GastoNuevo {
    pub concepto: String,
    pub monto: String,
    pub fecha: String,
    pub pagador: String,
    pub regla: ReglaDto,
}

async fn registrar_gasto_con<C: ClienteSocial, A: AlmacenSesion, R: Reloj>(
    cliente: &C,
    almacen: &A,
    reloj: &R,
    grupo_id: &str,
    gasto: GastoNuevo,
) -> Result<Value, ErrorSesionDto> {
    let concepto = gasto.concepto.trim();
    if concepto.is_empty() {
        return Err(campo("concepto", "Escribe el concepto del gasto."));
    }
    if gasto.pagador.trim().is_empty() {
        return Err(campo("pagador", "Elige quién pagó."));
    }
    // Misma validación que el servidor, antes de enviar.
    previsualizar_division(gasto.monto.clone(), gasto.regla.clone())?;

    let cuerpo = json!({
        "concepto": concepto,
        "monto": gasto.monto.trim(),
        "fecha": gasto.fecha.trim(),
        "pagador": gasto.pagador.trim(),
        "regla": gasto.regla,
    });
    llamar(
        cliente,
        almacen,
        reloj,
        peticion(MetodoHttp::Post, ruta_gastos_grupo(grupo_id), Some(cuerpo)),
    )
    .await
}

fn campo(campo: &str, mensaje: &str) -> ErrorSesionDto {
    ErrorSesionDto::Mensaje {
        campo: Some(campo.to_string()),
        mensaje: mensaje.to_string(),
    }
}

/// Texto con punto decimal ("100", "33.5"); sin separador de miles ni
/// notación científica.
fn leer_decimal(texto: &str) -> Option<Decimal> {
    let texto = texto.trim();
    let valido = !texto.is_empty()
        && texto.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && texto.bytes().filter(|b| *b == b'.').count() <= 1
        && !texto.starts_with('.')
        && !texto.ends_with('.');
    valido.then(|| Decimal::from_str(texto).ok()).flatten()
}

fn leer_regla(regla: &ReglaDto) -> Result<Regla, ErrorSesionDto> {
    let tipo = match regla.tipo.as_str() {
        "iguales" => TipoRegla::Iguales,
        "porcentajes" => TipoRegla::Porcentajes,
        "montos" => TipoRegla::Montos,
        _ => {
            return Err(campo(
                "regla",
                "Elige cómo dividir: partes iguales, porcentajes o montos.",
            ));
        }
    };
    let participantes = regla
        .participantes
        .iter()
        .map(|p| {
            let valor = match (&tipo, p.valor.as_deref().map(str::trim)) {
                (TipoRegla::Iguales, _) | (_, None | Some("")) => None,
                (_, Some(texto)) => Some(leer_decimal(texto).ok_or_else(|| {
                    campo(
                        "regla",
                        &format!("«{texto}» no es un valor válido para «{}».", p.usuario),
                    )
                })?),
            };
            Ok(Participante {
                usuario: p.usuario.trim().to_string(),
                valor,
            })
        })
        .collect::<Result<Vec<_>, ErrorSesionDto>>()?;
    Ok(Regla {
        tipo,
        participantes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aplicacion::fakes::{AlmacenSesionMemoria, ClienteSocialFalso, RelojFalso};
    use aplicacion::puertos::{ErrorClienteSocial, SesionGuardada, UsuarioSocial};

    const AHORA: &str = "2026-11-11T12:00:00Z";
    const VENCE: &str = "2026-11-11T13:00:00Z";

    fn esperar<F: std::future::Future>(futuro: F) -> F::Output {
        tauri::async_runtime::block_on(futuro)
    }

    fn con_sesion_guardada() -> AlmacenSesionMemoria {
        AlmacenSesionMemoria::con_sesion(SesionGuardada {
            token: "token-ana".to_string(),
            vence_en: VENCE.to_string(),
            usuario: UsuarioSocial {
                id: "u-1".to_string(),
                nombre_usuario: "ana".to_string(),
                nombre_visible: "Ana".to_string(),
                correo: "ana@ejemplo.com".to_string(),
                fecha_alta: AHORA.to_string(),
            },
        })
    }

    fn json_error(error: ErrorSesionDto) -> Value {
        serde_json::to_value(error).unwrap()
    }

    fn iguales(usuarios: &[&str]) -> ReglaDto {
        ReglaDto {
            tipo: "iguales".to_string(),
            participantes: usuarios
                .iter()
                .map(|u| ParticipanteDto {
                    usuario: u.to_string(),
                    valor: None,
                })
                .collect(),
        }
    }

    fn con_valores(tipo: &str, valores: &[(&str, &str)]) -> ReglaDto {
        ReglaDto {
            tipo: tipo.to_string(),
            participantes: valores
                .iter()
                .map(|(u, v)| ParticipanteDto {
                    usuario: u.to_string(),
                    valor: Some(v.to_string()),
                })
                .collect(),
        }
    }

    #[test]
    fn la_vista_previa_reparte_el_residuo_en_orden_alfabetico() {
        let partes =
            previsualizar_division("100.00".to_string(), iguales(&["carla", "ana", "beto"]))
                .unwrap();

        assert_eq!(
            partes,
            vec![
                ParteDto {
                    usuario: "ana".into(),
                    monto: "33.34".into(),
                    con_residuo: true
                },
                ParteDto {
                    usuario: "beto".into(),
                    monto: "33.33".into(),
                    con_residuo: false
                },
                ParteDto {
                    usuario: "carla".into(),
                    monto: "33.33".into(),
                    con_residuo: false
                },
            ]
        );
    }

    #[test]
    fn la_vista_previa_dice_la_diferencia_exacta() {
        let error = previsualizar_division(
            "100.00".to_string(),
            con_valores("porcentajes", &[("ana", "50"), ("beto", "45")]),
        )
        .unwrap_err();
        assert_eq!(
            json_error(error),
            json!({ "campo": "regla", "mensaje": "Los porcentajes suman 95; faltan 5" })
        );

        let error = previsualizar_division(
            "100.00".to_string(),
            con_valores("montos", &[("ana", "60"), ("beto", "58")]),
        )
        .unwrap_err();
        assert_eq!(
            json_error(error),
            json!({ "campo": "regla", "mensaje": "Los montos suman 118,00; sobran 18,00" })
        );
    }

    #[test]
    fn la_vista_previa_rechaza_textos_invalidos_en_su_campo() {
        let campo_de =
            |monto: &str, regla: ReglaDto| match previsualizar_division(monto.to_string(), regla) {
                Err(ErrorSesionDto::Mensaje { campo, .. }) => campo,
                otro => panic!("se esperaba un error con campo: {otro:?}"),
            };

        assert_eq!(campo_de("abc", iguales(&["ana"])).as_deref(), Some("monto"));
        assert_eq!(
            campo_de("1.000,50", iguales(&["ana"])).as_deref(),
            Some("monto")
        );
        assert_eq!(campo_de("0", iguales(&["ana"])).as_deref(), Some("monto"));
        assert_eq!(
            campo_de("10.005", iguales(&["ana"])).as_deref(),
            Some("monto")
        );
        assert_eq!(campo_de("10", iguales(&[])).as_deref(), Some("regla"));
        assert_eq!(
            campo_de("10", con_valores("porcentajes", &[("ana", "cien")])).as_deref(),
            Some("regla")
        );
        assert_eq!(
            campo_de(
                "10",
                ReglaDto {
                    tipo: "otra".into(),
                    participantes: vec![]
                }
            )
            .as_deref(),
            Some("regla")
        );
    }

    #[test]
    fn sin_sesion_lo_compartido_pide_iniciar_sesion() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = AlmacenSesionMemoria::nuevo();

        let error = esperar(llamar(
            &cliente,
            &almacen,
            &RelojFalso::nuevo(AHORA),
            peticion(MetodoHttp::Get, RUTA_GRUPOS, None),
        ))
        .unwrap_err();

        assert_eq!(json_error(error), json!({ "sin_sesion": true }));
        assert_eq!(cliente.ultima_peticion(), None, "no se llama al servidor");
    }

    #[test]
    fn con_sesion_vencida_tambien_pide_iniciar_sesion() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = con_sesion_guardada();

        let error = esperar(llamar(
            &cliente,
            &almacen,
            &RelojFalso::nuevo(VENCE),
            peticion(MetodoHttp::Get, RUTA_GRUPOS, None),
        ))
        .unwrap_err();

        assert_eq!(json_error(error), json!({ "sin_sesion": true }));
        assert_eq!(almacen.leer().unwrap(), None);
    }

    #[test]
    fn manda_el_token_y_devuelve_la_respuesta_tal_cual() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        cliente.responder_social(Ok(r#"[{"id":"g-1","nombre":"Viaje"}]"#.to_string()));
        let almacen = con_sesion_guardada();

        let grupos = esperar(llamar(
            &cliente,
            &almacen,
            &RelojFalso::nuevo(AHORA),
            peticion(MetodoHttp::Get, RUTA_GRUPOS, None),
        ))
        .unwrap();

        assert_eq!(grupos, json!([{ "id": "g-1", "nombre": "Viaje" }]));
        let (token, enviada) = cliente.ultima_peticion().unwrap();
        assert_eq!(token, "token-ana");
        assert_eq!(enviada.ruta, "/grupos");
    }

    #[test]
    fn si_el_servidor_rechaza_el_token_se_olvida_la_sesion() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        cliente.invalidar_tokens();
        let almacen = con_sesion_guardada();

        let error = esperar(llamar(
            &cliente,
            &almacen,
            &RelojFalso::nuevo(AHORA),
            peticion(MetodoHttp::Get, RUTA_GRUPOS, None),
        ))
        .unwrap_err();

        assert_eq!(json_error(error), json!({ "sin_sesion": true }));
        assert_eq!(almacen.leer().unwrap(), None);
    }

    #[test]
    fn el_404_y_el_403_del_servidor_llegan_como_mensaje() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = con_sesion_guardada();
        for (estado, codigo, mensaje) in [
            (404, "grupo_no_encontrado", "El grupo no existe."),
            (
                403,
                "solo_administrador",
                "Solo el administrador puede invitar.",
            ),
        ] {
            cliente.responder_social(Err(ErrorClienteSocial::Rechazada {
                estado,
                codigo: codigo.to_string(),
                mensaje: mensaje.to_string(),
                campo: None,
            }));

            let error = esperar(llamar(
                &cliente,
                &almacen,
                &RelojFalso::nuevo(AHORA),
                peticion(MetodoHttp::Get, ruta_grupo("g-9"), None),
            ))
            .unwrap_err();

            assert_eq!(json_error(error), json!({ "mensaje": mensaje }));
        }
    }

    #[test]
    fn sin_conexion_lo_dice_sin_tocar_la_sesion() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        cliente.apagar(true);
        let almacen = con_sesion_guardada();

        let error = esperar(llamar(
            &cliente,
            &almacen,
            &RelojFalso::nuevo(AHORA),
            peticion(MetodoHttp::Get, RUTA_GRUPOS, None),
        ))
        .unwrap_err();

        assert_eq!(json_error(error), json!({ "sin_conexion": true }));
        assert!(almacen.leer().unwrap().is_some());
    }

    fn gasto(regla: ReglaDto) -> GastoNuevo {
        GastoNuevo {
            concepto: "Cena".to_string(),
            monto: "100.00".to_string(),
            fecha: "2026-11-11".to_string(),
            pagador: "ana".to_string(),
            regla,
        }
    }

    #[test]
    fn registrar_gasto_envia_el_contrato_a_la_ruta_del_grupo() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        cliente.responder_social(Ok(r#"{"id":"gasto-1"}"#.to_string()));
        let almacen = con_sesion_guardada();

        esperar(registrar_gasto_con(
            &cliente,
            &almacen,
            &RelojFalso::nuevo(AHORA),
            "g-1",
            gasto(iguales(&["ana", "beto", "carla"])),
        ))
        .unwrap();

        let (_, enviada) = cliente.ultima_peticion().unwrap();
        assert_eq!(enviada.metodo, MetodoHttp::Post);
        assert_eq!(enviada.ruta, "/grupos/g-1/gastos");
        let cuerpo: Value = serde_json::from_str(enviada.cuerpo.as_deref().unwrap()).unwrap();
        assert_eq!(
            cuerpo,
            json!({
                "concepto": "Cena",
                "monto": "100.00",
                "fecha": "2026-11-11",
                "pagador": "ana",
                "regla": {
                    "tipo": "iguales",
                    "participantes": [{ "usuario": "ana" }, { "usuario": "beto" }, { "usuario": "carla" }]
                }
            })
        );
    }

    #[test]
    fn un_gasto_que_no_cuadra_no_se_envia() {
        let cliente = ClienteSocialFalso::nuevo(VENCE);
        let almacen = con_sesion_guardada();

        let error = esperar(registrar_gasto_con(
            &cliente,
            &almacen,
            &RelojFalso::nuevo(AHORA),
            "g-1",
            gasto(con_valores("porcentajes", &[("ana", "50"), ("beto", "45")])),
        ))
        .unwrap_err();

        assert_eq!(
            json_error(error),
            json!({ "campo": "regla", "mensaje": "Los porcentajes suman 95; faltan 5" })
        );
        assert_eq!(cliente.ultima_peticion(), None);
    }

    #[test]
    fn los_ids_no_pueden_cambiar_la_ruta() {
        assert_eq!(ruta_grupo("g-1"), "/grupos/g-1");
        assert_eq!(ruta_grupo("../usuarios"), "/grupos/..%2Fusuarios");
        assert_eq!(
            ruta_buscar_usuario("ana&x=1"),
            "/usuarios?usuario=ana%26x%3D1"
        );
    }

    #[test]
    fn las_rutas_son_las_del_servidor() {
        assert_eq!(ruta_buscar_usuario("ana"), "/usuarios?usuario=ana");
        assert_eq!(ruta_respuesta_amistad("a-1"), "/amistades/a-1/respuesta");
        assert_eq!(ruta_amistad("a-1"), "/amistades/a-1");
        assert_eq!(ruta_miembros_grupo("g-1"), "/grupos/g-1/miembros");
        assert_eq!(
            ruta_respuesta_invitacion_grupo("g-1"),
            "/grupos/g-1/miembros/yo/respuesta"
        );
        assert_eq!(ruta_gastos_grupo("g-1"), "/grupos/g-1/gastos");
    }

    #[test]
    fn crear_grupo_envia_moneda_y_omite_opcionales_vacios() {
        assert_eq!(
            cuerpo_crear_grupo(" Viaje ", "USD", Some(" ".to_string()), None),
            json!({ "nombre": "Viaje", "moneda": "USD" })
        );
        assert_eq!(
            cuerpo_crear_grupo(
                "Viaje",
                "USD",
                Some("Playa".to_string()),
                Some("2026-12-01".to_string())
            ),
            json!({ "nombre": "Viaje", "moneda": "USD", "descripcion": "Playa", "fecha_actividad": "2026-12-01" })
        );
    }
}
