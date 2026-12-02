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

const FORZAR_SIMULACION = false;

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

const checkIsTauri = () => 
  !FORZAR_SIMULACION && typeof window !== 'undefined' && Boolean((window as any).__TAURI_INTERNALS__);

// --- FUNCIONES DE AMISTADES ---
export async function buscarUsuario(nombreUsuario: string): Promise<UsuarioSocial> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    const usuariosMock: UsuarioSocial[] = [
      { id: 'usr-8', nombre_usuario: 'smartinez', nombre_visible: 'Sofia Martinez' },
      { id: 'usr-9', nombre_usuario: 'lalberto', nombre_visible: 'Luis Alberto' },
      { id: 'usr-10', nombre_usuario: 'beto', nombre_visible: 'Beto Rodríguez' },
      { id: 'usr-11', nombre_usuario: 'carla', nombre_visible: 'Carla Gómez' },
    ];
    const encontrado = usuariosMock.find((u) => u.nombre_usuario === nombreUsuario.trim());
    if (!encontrado) throw { codigo: 404, mensaje: 'No se encontró ningún usuario con ese nombre de usuario exacto.' };
    return encontrado;
  }
  // El servidor no devuelve id ni correo: el nombre de usuario identifica.
  const encontrado = await invoke<{ nombre_usuario: string; nombre_visible: string }>('buscar_usuario', {
    nombre_usuario: nombreUsuario.trim(),
  });
  return { id: encontrado.nombre_usuario, ...encontrado };
}

export async function invitarAmigo(nombreUsuario: string): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return;
  }
  await invoke('invitar_amigo', { nombre_usuario: nombreUsuario.trim() });
}

export async function responderAmistad(idSolicitud: string, aceptar: boolean): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    return;
  }
  await invoke('responder_amistad', { amistad_id: idSolicitud, aceptar });
}

export async function listarAmistades(): Promise<ListarAmistadesResponse> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    return {
      amigos: [
        { id: '1', nombre_usuario: 'beto', nombre_visible: 'Beto Rodríguez' },
        { id: '2', nombre_usuario: 'carla', nombre_visible: 'Carla Gómez' },
      ],
      solicitudes_recibidas: [],
      solicitudes_enviadas: []
    };
  }
  const datos = await invoke<AmistadesServidor>('listar_amistades');
  return {
    amigos: datos.amigos.map(aUsuario),
    solicitudes_recibidas: datos.recibidas.map((a) => ({ id: a.amistad_id, usuario: aUsuario(a) })),
    solicitudes_enviadas: datos.enviadas.map(aUsuario),
  };
}

export async function eliminarAmistad(idAmigo: string): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    return;
  }
  // `idAmigo` es el id de la amistad (`amistad_id`), no el del usuario.
  await invoke('eliminar_amistad', { amistad_id: idAmigo });
}

// --- FUNCIONES DE GRUPOS Y GASTOS ---

const categoriasGrupoSimuladas: Record<string, string> = {};

export async function crearGrupo(datosGrupo: CrearGrupoRequest): Promise<GrupoResumen> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return { 
      id: `grp-${Date.now()}`, 
      nombre: datosGrupo.nombre, 
      descripcion: datosGrupo.descripcion,
      moneda: datosGrupo.moneda,
      actividad_fecha: datosGrupo.actividad_fecha,
      creador: 'ana',
      categoria_id: null,
    };
  }
  const creado = await invoke<GrupoServidor & { administrador_id: string }>('crear_grupo', {
    nombre: datosGrupo.nombre,
    moneda: datosGrupo.moneda,
    descripcion: datosGrupo.descripcion || null,
    fecha_actividad: datosGrupo.actividad_fecha || null,
  });
  return aGrupo(creado);
}

export async function listarGrupos(): Promise<ListarGruposResponse> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    return {
      grupos: [
        { id: 'grp-1', nombre: 'Viaje a la Playa', moneda: 'USD', actividad_fecha: 'Marzo 2026', creador: 'ana', categoria_id: categoriasGrupoSimuladas['grp-1'] ?? null },
        { id: 'grp-2', nombre: 'Almuerzos Oficina', moneda: 'USD', actividad_fecha: 'Semanal', creador: 'beto', categoria_id: categoriasGrupoSimuladas['grp-2'] ?? null }
      ],
      invitaciones_pendientes: [
        { id: 'grp-3', nombre: 'Cena Cumpleaños', moneda: 'USD', actividad_fecha: 'Fin de semana', creador: 'carla', estado_invitacion: 'pendiente' }
      ]
    };
  }
  const datos = await invoke<{ grupos: GrupoServidor[]; invitaciones: GrupoServidor[] }>('listar_grupos');
  return {
    grupos: datos.grupos.map((g) => aGrupo(g)),
    invitaciones_pendientes: datos.invitaciones.map((g) => ({ ...aGrupo(g), estado_invitacion: 'pendiente' })),
  };
}

export async function verGrupo(idGrupo: string): Promise<DetalleGrupo> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    return {
      grupo: {
        id: idGrupo,
        nombre: 'Viaje a la Playa',
        moneda: 'USD',
        actividad_fecha: 'Marzo 2026',
        creador: 'ana',
        categoria_id: categoriasGrupoSimuladas[idGrupo] ?? null,
      },
      miembros: ['ana', 'beto', 'carla'],
      gastos: [
        {
          id: 'gst-1',
          concepto: 'Posada y Alquiler',
          monto: '100.00',
          fecha: '2026-11-01',
          pagador: 'ana',
          partes: [
            { usuario: 'ana', monto: '33.34', con_residuo: true },
            { usuario: 'beto', monto: '33.33', con_residuo: false },
            { usuario: 'carla', monto: '33.33', con_residuo: false },
          ]
        }
      ],
      balances: [
        { usuario: 'ana', balance: '66.66' },
        { usuario: 'beto', balance: '-33.33' },
        { usuario: 'carla', balance: '-33.33' }
      ]
    };
  }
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
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return;
  }
  await invoke('invitar_a_grupo', { grupo_id: grupoId, nombre_usuario: nombreUsuario.trim() });
}

export async function responderInvitacionGrupo(grupoId: string, aceptar: boolean): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    return;
  }
  await invoke('responder_invitacion_grupo', { grupo_id: grupoId, aceptar });
}

export async function elegirCategoriaGrupo(grupoId: string, categoriaId: string): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    categoriasGrupoSimuladas[grupoId] = categoriaId;
    return;
  }
  await invoke('elegir_categoria_grupo', {
    grupo_id: grupoId,
    categoria_id: categoriaId,
  });
}

export async function registrarGastoGrupo(grupoId: string, gasto: RegistrarGastoRequest): Promise<Gasto> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    return {
      id: `gst-${Date.now()}`,
      ...gasto,
      partes: gasto.regla.participantes.map((p, idx) => ({
        usuario: p.usuario,
        monto: (parseFloat(gasto.monto) / gasto.regla.participantes.length).toFixed(2),
        con_residuo: idx === 0
      }))
    };
  }
  return await invoke<Gasto>('registrar_gasto_grupo', { grupo_id: grupoId, ...gasto, regla: { ...gasto.regla } });
}

export async function previsualizarDivision(monto: string, regla: ReglaGasto): Promise<ParteGasto[]> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 100));
    const total = parseFloat(monto) || 0;
    const num = regla.participantes.length || 1;
    const base = (Math.floor((total / num) * 100) / 100).toFixed(2);
    
    const ordenados = [...regla.participantes].sort((a, b) => a.usuario.localeCompare(b.usuario));
    const primerUsuario = ordenados[0]?.usuario;

    return regla.participantes.map((p) => {
      const esPrimero = p.usuario === primerUsuario;
      const cuota = esPrimero ? (parseFloat(base) + 0.01).toFixed(2) : base;
      return { usuario: p.usuario, monto: cuota, con_residuo: esPrimero };
    });
  }
  return await invoke<ParteGasto[]>('previsualizar_division', { monto, regla: { ...regla } });
}
