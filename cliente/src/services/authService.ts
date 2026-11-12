import { invoke } from '@tauri-apps/api/core';

export interface DatosUsuario {
  id: string;
  nombre_usuario: string;
  nombre_visible: string;
  correo: string;
  fecha_alta: string;
}

export interface RespuestaEstadoSesion {
  activa: boolean;
  usuario: DatosUsuario | null;
  vencida: boolean;
}

export interface RespuestaInicioSesion {
  nombre_visible: string;
}

export interface RegistrarUsuarioRequest {
  nombre_usuario: string;
  nombre_visible: string;
  correo: string;
  contrasena: string;
}

export interface IniciarSesionRequest {
  correo: string;
  contrasena: string;
}

// Bandera para forzar simulación web si se desea probar sin backend
const FORZAR_SIMULACION = false;

// Estado temporal en memoria para pruebas locales en el navegador
let sesionMock: DatosUsuario | null = null;

export async function registrarUsuario(params: RegistrarUsuarioRequest): Promise<DatosUsuario> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    
    if (params.contrasena.length < 10) {
      throw { campo: 'contrasena', mensaje: 'La contraseña debe tener al menos 10 caracteres.' };
    }
    if (params.correo === 'duplicado@correo.com') {
      throw { campo: 'correo', mensaje: 'Este correo ya está registrado.' };
    }

    const nuevo: DatosUsuario = {
      id: 'usr-mock-1',
      nombre_usuario: params.nombre_usuario,
      nombre_visible: params.nombre_visible,
      correo: params.correo.toLowerCase(),
      fecha_alta: '2026-11-07',
    };
    sesionMock = nuevo;
    return nuevo;
  }

  return await invoke<DatosUsuario>('registrar_usuario', {...params});
}

export async function iniciarSesion(params: IniciarSesionRequest): Promise<RespuestaInicioSesion> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));

    if (params.contrasena === 'malacontrasena' || params.correo === 'noexiste@correo.com') {
      throw { mensaje: 'Correo o contraseña incorrectos.' };
    }

    sesionMock = {
      id: 'usr-mock-1',
      nombre_usuario: 'luisferrera',
      nombre_visible: 'Luis Ferrera',
      correo: params.correo.toLowerCase(),
      fecha_alta: '2026-11-07',
    };
    return { nombre_visible: sesionMock.nombre_visible };
  }

  return await invoke<RespuestaInicioSesion>('iniciar_sesion', {...params});
}

export async function cerrarSesion(): Promise<void> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    sesionMock = null;
    return;
  }

  return await invoke<void>('cerrar_sesion');
}

export async function estadoSesion(): Promise<RespuestaEstadoSesion> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    return {
      activa: sesionMock !== null,
      usuario: sesionMock,
      vencida: false,
    };
  }

  return await invoke<RespuestaEstadoSesion>('estado_sesion');
}
