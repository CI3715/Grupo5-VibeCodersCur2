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

export async function registrarUsuario(params: RegistrarUsuarioRequest): Promise<DatosUsuario> {
  return await invoke<DatosUsuario>('registrar_usuario', { ...params });
}

export async function iniciarSesion(params: IniciarSesionRequest): Promise<RespuestaInicioSesion> {
  return await invoke<RespuestaInicioSesion>('iniciar_sesion', { ...params });
}

export async function cerrarSesion(): Promise<void> {
  return await invoke<void>('cerrar_sesion');
}

export async function estadoSesion(): Promise<RespuestaEstadoSesion> {
  return await invoke<RespuestaEstadoSesion>('estado_sesion');
}
