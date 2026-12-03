import { invoke } from '@tauri-apps/api/core';

// --- INTERFACES DE AMISTADES ---
export interface UsuarioSocial {
  id: string;
  nombre_usuario: string;
  nombre_visible: string;
}

export interface SolicitudAmistadRecibida {
  id: string;
  usuario: UsuarioSocial;
}

export interface ListarAmistadesResponse {
  amigos: UsuarioSocial[];
  solicitudes_recibidas: SolicitudAmistadRecibida[];
  solicitudes_enviadas: UsuarioSocial[];
}

// --- INTERFACES DE GRUPOS Y GASTOS ---
export interface CrearGrupoRequest {
  nombre: string;
  descripcion?: string;
  moneda: string;
  actividad_fecha: string;
}

export interface GrupoResumen {
  id: string;
  nombre: string;
  descripcion?: string;
  moneda: string;
  actividad_fecha: string;
  creador: string;
  estado_invitacion?: 'pendiente' | 'aceptado';
  categoria_id?: string | null;
}

export interface ParteGasto {
  usuario: string;
  monto: string;
  con_residuo: boolean;
}

export interface ParticipanteRegla {
  usuario: string;
  valor?: string;
}

export interface ReglaGasto {
  tipo: 'iguales' | 'porcentajes' | 'montos';
  participantes: ParticipanteRegla[];
}

export interface Gasto {
  id: string;
  concepto: string;
  monto: string;
  fecha: string;
  pagador: string;
  partes: ParteGasto[];
}

export interface BalanceUsuario {
  usuario: string;
  balance: string;
}

export interface DetalleGrupo {
  grupo: {
    id: string;
    nombre: string;
    descripcion?: string;
    moneda: string;
    actividad_fecha: string;
    creador: string;
    categoria_id?: string | null;
  };
  miembros: string[]; // Nombres de usuario de los miembros que ya aceptaron
  gastos: Gasto[];
  balances: BalanceUsuario[];
}

export interface ListarGruposResponse {
  grupos: GrupoResumen[];
  invitaciones_pendientes: GrupoResumen[];
}

export interface RegistrarGastoRequest {
  concepto: string;
  monto: string;
  fecha: string;
  pagador: string;
  regla: ReglaGasto;
}

// --- Respuestas tal como las devuelve el servidor (ver servidor/openapi.yaml) ---
// Los comandos Tauri las entregan sin cambios; aquí se adaptan a los tipos que
// usan las pantallas.
interface AmistadServidor {
  amistad_id: string;
  nombre_usuario: string;
  nombre_visible: string;
  fecha_alta?: string;
}
interface AmistadesServidor {
  amigos: AmistadServidor[];
  enviadas: AmistadServidor[];
  recibidas: AmistadServidor[];
}
interface GrupoServidor {
  id?: string;
  grupo_id?: string;
  nombre: string;
  descripcion?: string | null;
  moneda: string;
  fecha_actividad?: string | null;
  categoria_id?: string | null;
}
interface DetalleGrupoServidor {
  grupo: GrupoServidor;
  miembros: { usuario: string; rol: string }[];
  gastos: Gasto[];
  balances: BalanceUsuario[];
}

const aUsuario = (a: AmistadServidor): UsuarioSocial => ({
  id: a.amistad_id,
  nombre_usuario: a.nombre_usuario,
  nombre_visible: a.nombre_visible,
});

const aGrupo = (g: GrupoServidor, creador = ''): GrupoResumen => ({
  id: g.id ?? g.grupo_id ?? '',
  nombre: g.nombre,
  descripcion: g.descripcion ?? undefined,
  moneda: g.moneda,
  actividad_fecha: g.fecha_actividad ?? '',
  creador,
  categoria_id: g.categoria_id ?? null,
});

// --- FUNCIONES DE AMISTADES ---
export async function buscarUsuario(nombreUsuario: string): Promise<UsuarioSocial> {
  // El servidor no devuelve id ni correo: el nombre de usuario identifica.
  const encontrado = await invoke<{ nombre_usuario: string; nombre_visible: string }>('buscar_usuario', {
    nombre_usuario: nombreUsuario.trim(),
  });
  return { id: encontrado.nombre_usuario, ...encontrado };
}

export async function invitarAmigo(nombreUsuario: string): Promise<void> {
  await invoke('invitar_amigo', { nombre_usuario: nombreUsuario.trim() });
}

export async function responderAmistad(idSolicitud: string, aceptar: boolean): Promise<void> {
  await invoke('responder_amistad', { amistad_id: idSolicitud, aceptar });
}

export async function listarAmistades(): Promise<ListarAmistadesResponse> {
  const datos = await invoke<AmistadesServidor>('listar_amistades');
  return {
    amigos: datos.amigos.map(aUsuario),
    solicitudes_recibidas: datos.recibidas.map((a) => ({ id: a.amistad_id, usuario: aUsuario(a) })),
    solicitudes_enviadas: datos.enviadas.map(aUsuario),
  };
}

export async function eliminarAmistad(idAmigo: string): Promise<void> {
  // `idAmigo` es el id de la amistad (`amistad_id`), no el del usuario.
  await invoke('eliminar_amistad', { amistad_id: idAmigo });
}

// --- FUNCIONES DE GRUPOS Y GASTOS ---

export async function crearGrupo(datosGrupo: CrearGrupoRequest): Promise<GrupoResumen> {
  const creado = await invoke<GrupoServidor & { administrador_id: string }>('crear_grupo', {
    nombre: datosGrupo.nombre,
    moneda: datosGrupo.moneda,
    descripcion: datosGrupo.descripcion || null,
    fecha_actividad: datosGrupo.actividad_fecha || null,
  });
  return aGrupo(creado);
}

export async function listarGrupos(): Promise<ListarGruposResponse> {
  const datos = await invoke<{ grupos: GrupoServidor[]; invitaciones: GrupoServidor[] }>('listar_grupos');
  return {
    grupos: datos.grupos.map((g) => aGrupo(g)),
    invitaciones_pendientes: datos.invitaciones.map((g) => ({ ...aGrupo(g), estado_invitacion: 'pendiente' })),
  };
}

export async function verGrupo(idGrupo: string): Promise<DetalleGrupo> {
  const datos = await invoke<DetalleGrupoServidor>('ver_grupo', { grupo_id: idGrupo });
  const administrador = datos.miembros.find((m) => m.rol === 'administrador')?.usuario ?? '';
  return {
    grupo: { ...aGrupo(datos.grupo, administrador), id: idGrupo },
    miembros: datos.miembros.map((m) => m.usuario),
    gastos: datos.gastos,
    balances: datos.balances,
  };
}

export async function invitarAGrupo(grupoId: string, nombreUsuario: string): Promise<void> {
  await invoke('invitar_a_grupo', { grupo_id: grupoId, nombre_usuario: nombreUsuario.trim() });
}

export async function responderInvitacionGrupo(grupoId: string, aceptar: boolean): Promise<void> {
  await invoke('responder_invitacion_grupo', { grupo_id: grupoId, aceptar });
}

/** Categoría local elegida para los gastos del grupo; '' es "Otros gastos". */
export async function obtenerCategoriaGrupo(grupoId: string): Promise<string> {
  const res = await invoke<string | null>('obtener_categoria_grupo', { grupo_id: grupoId });
  return res ?? '';
}

export async function elegirCategoriaGrupo(grupoId: string, categoriaId: string): Promise<void> {
  await invoke('elegir_categoria_grupo', {
    grupo_id: grupoId,
    categoria_id: categoriaId,
  });
}

export async function registrarGastoGrupo(grupoId: string, gasto: RegistrarGastoRequest): Promise<Gasto> {
  return await invoke<Gasto>('registrar_gasto_grupo', {
    grupo_id: grupoId,
    ...gasto,
    regla: { ...gasto.regla },
  });
}

export async function previsualizarDivision(monto: string, regla: ReglaGasto): Promise<ParteGasto[]> {
  return await invoke<ParteGasto[]>('previsualizar_division', {
    monto,
    regla: { ...regla },
  });
}
