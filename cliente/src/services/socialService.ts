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
  return await invoke<UsuarioSocial>('buscar_usuario', { nombreUsuario: nombreUsuario.trim() });
}

export async function invitarAmigo(nombreUsuario: string): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return;
  }
  return await invoke<void>('invitar_amigo', { nombreUsuario: nombreUsuario.trim() });
}

export async function responderAmistad(idSolicitud: string, aceptar: boolean): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    return;
  }
  return await invoke<void>('responder_amistad', { id: idSolicitud, aceptar });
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
  return await invoke<ListarAmistadesResponse>('listar_amistades');
}

export async function eliminarAmistad(idAmigo: string): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    return;
  }
  return await invoke<void>('eliminar_amistad', { id: idAmigo });
}

// --- FUNCIONES DE GRUPOS Y GASTOS ---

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
      creador: 'ana' 
    };
  }
  return await invoke<GrupoResumen>('crear_grupo', {...datosGrupo});
}

export async function listarGrupos(): Promise<ListarGruposResponse> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    return {
      grupos: [
        { id: 'grp-1', nombre: 'Viaje a la Playa', moneda: 'USD', actividad_fecha: 'Marzo 2026', creador: 'ana' },
        { id: 'grp-2', nombre: 'Almuerzos Oficina', moneda: 'USD', actividad_fecha: 'Semanal', creador: 'beto' }
      ],
      invitaciones_pendientes: [
        { id: 'grp-3', nombre: 'Cena Cumpleaños', moneda: 'USD', actividad_fecha: 'Fin de semana', creador: 'carla', estado_invitacion: 'pendiente' }
      ]
    };
  }
  return await invoke<ListarGruposResponse>('listar_grupos');
}

export async function verGrupo(idGrupo: string): Promise<DetalleGrupo> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    return {
      grupo: { id: idGrupo, nombre: 'Viaje a la Playa', moneda: 'USD', actividad_fecha: 'Marzo 2026', creador: 'ana' },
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
  return await invoke<DetalleGrupo>('ver_grupo', { id: idGrupo });
}

export async function invitarAGrupo(grupoId: string, nombreUsuario: string): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return;
  }
  return await invoke<void>('invitar_a_grupo', { id: grupoId, nombreUsuario });
}

export async function responderInvitacionGrupo(grupoId: string, aceptar: boolean): Promise<void> {
  const isTauri = checkIsTauri();
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    return;
  }
  return await invoke<void>('responder_invitacion_grupo', { id: grupoId, aceptar });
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
  return await invoke<Gasto>('registrar_gasto_grupo', { id: grupoId, ...gasto });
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
  return await invoke<ParteGasto[]>('previsualizar_division', { monto, regla });
}
