'use client';

import { useState, useEffect } from 'react';
import { useRouter } from 'next/navigation';
import { estadoSesion, cerrarSesion, DatosUsuario } from '../../services/authService';
import {
  GrupoResumen,
  DetalleGrupo,
  listarGrupos,
  verGrupo,
  invitarAGrupo,
  responderInvitacionGrupo,
  listarAmistades,
  UsuarioSocial
} from '../../services/socialService';
import { listarMonedas, MonedaCatalogo } from '../../services/cambioService';
import Link from 'next/link';
import FormularioGrupo from '../../components/FormularioGrupo';
import FormularioGastoGrupo from '../../components/FormularioGastoGrupo';

export default function GruposPage() {
  const router = useRouter();
  const [cargando, setCargando] = useState(true);
  const [sinConexion, setSinConexion] = useState(false);
  const [errorGeneral, setErrorGeneral] = useState<string | null>(null);

  // Navegación y sesión
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);

  // Estados de datos
  const [grupos, setGrupos] = useState<GrupoResumen[]>([]);
  const [invitacionesPendientes, setInvitacionesPendientes] = useState<GrupoResumen[]>([]);
  const [grupoActivoId, setGrupoActivoId] = useState<string | null>(null);
  const [detalleGrupo, setDetalleGrupo] = useState<DetalleGrupo | null>(null);

  // Catálogo de monedas
  const [monedasCatalogo, setMonedasCatalogo] = useState<MonedaCatalogo[]>([]);

  // Invitar a Grupo
  const [misAmigos, setMisAmigos] = useState<UsuarioSocial[]>([]);
  const [amigoAInvitar, setAmigoAInvitar] = useState('');
  const [invitando, setInvitando] = useState(false);

  // Modales y avisos
  const [mostrarModalCrearGrupo, setMostrarModalCrearGrupo] = useState(false);
  const [mostrarModalGasto, setMostrarModalGasto] = useState(false);
  const [aviso, setAviso] = useState<string | null>(null);

  const obtenerSimboloMoneda = (codigoMoneda?: string) => {
    if (!codigoMoneda) return '$';
    const monedaEncontrada = monedasCatalogo.find(
      (m) => m.codigo.toUpperCase() === codigoMoneda.toUpperCase()
    );
    if (monedaEncontrada) return monedaEncontrada.simbolo;

    switch (codigoMoneda.toUpperCase()) {
      case 'USD': return '$';
      case 'EUR': return '€';
      case 'VES': return 'Bs.';
      default: return codigoMoneda;
    }
  };

  const limpiarEstadoLocal = () => {
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
    setGrupos([]);
    setInvitacionesPendientes([]);
    setGrupoActivoId(null);
    setDetalleGrupo(null);
  };

  // Entrega 5: vencida: true llega una sola vez -> redirige con el aviso exacto
  const redirigirPorSesionVencida = () => {
    limpiarEstadoLocal();
    localStorage.setItem('aviso_sesion', 'Tu sesión venció, inicia sesión de nuevo');
    router.push('/login');
  };

  // Cierre de sesión manual
  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {
      // Ignorar si ya estaba cerrada
    }
    limpiarEstadoLocal();
    router.push('/login');
  };

  // Maneja errores del contrato Tauri: { sin_conexion: true } o { campo?, mensaje }
  const manejarErrorContrato = async (err: any, setterMensaje?: (msg: string) => void) => {
    if (err?.sin_conexion) {
      setSinConexion(true);
      return;
    }

    try {
      const sesionActual = await estadoSesion();
      if (sesionActual.vencida) {
        redirigirPorSesionVencida();
        return;
      }
      if (!sesionActual.activa) {
        limpiarEstadoLocal();
        return;
      }
    } catch {
      // Continuar con el mensaje de error recibido
    }

    if (err?.mensaje) {
      if (setterMensaje) {
        setterMensaje(err.mensaje);
      } else {
        setErrorGeneral(err.mensaje);
      }
    }
  };

  const cargarDatos = async () => {
    try {
      const resGrupos = await listarGrupos();
      setGrupos(resGrupos.grupos);
      setInvitacionesPendientes(resGrupos.invitaciones_pendientes);

      const resAmigos = await listarAmistades();
      setMisAmigos(resAmigos.amigos);

      try {
        const catalogo = await listarMonedas();
        setMonedasCatalogo(catalogo);
      } catch {
        setMonedasCatalogo([
          { codigo: 'USD', nombre: 'Dólar estadounidense', simbolo: '$', decimales: 2, de_fabrica: true },
          { codigo: 'VES', nombre: 'Bolívar', simbolo: 'Bs.', decimales: 2, de_fabrica: true }
        ]);
      }

      if (resGrupos.grupos.length > 0) {
        const existeActual = resGrupos.grupos.some((g) => g.id === grupoActivoId);
        if (!grupoActivoId || !existeActual) {
          setGrupoActivoId(resGrupos.grupos[0].id);
        } else {
          await cargarDetalle(grupoActivoId);
        }
      } else {
        setGrupoActivoId(null);
        setDetalleGrupo(null);
      }
    } catch (err: any) {
      await manejarErrorContrato(err);
    }
  };

  const cargarDetalle = async (id: string) => {
    try {
      const detalle = await verGrupo(id);
      setDetalleGrupo(detalle);
    } catch (err: any) {
      await manejarErrorContrato(err);
    }
  };

  useEffect(() => {
    const init = async () => {
      setCargando(true);
      setSinConexion(false);
      setErrorGeneral(null);

      try {
        const sesion = await estadoSesion();

        // Entrega 5: Si el token expiró, avisar y mandar a /login
        if (sesion.vencida) {
          redirigirPorSesionVencida();
          return;
        }

        // Entrega 6: Sin sesión -> no redirige; muestra invitación a iniciar sesión
        if (!sesion.activa) {
          setSesionActiva(false);
          setUsuario(null);
          return;
        }

        setSesionActiva(true);
        setUsuario(sesion.usuario);
        await cargarDatos();
      } catch (err: any) {
        if (err?.sin_conexion) {
          setSinConexion(true);
        } else if (err?.mensaje) {
          setErrorGeneral(err.mensaje);
        }
      } finally {
        setCargando(false);
      }
    };
    init();
  }, [router]);

  useEffect(() => {
    if (sesionActiva && grupoActivoId) {
      cargarDetalle(grupoActivoId);
    }
  }, [grupoActivoId, sesionActiva]);

  const handleInvitarAmigo = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!grupoActivoId || !amigoAInvitar) return;
    setSinConexion(false);
    setInvitando(true);
    try {
      await invitarAGrupo(grupoActivoId, amigoAInvitar);
      setAviso(`Invitación enviada a @${amigoAInvitar}.`);
      setAmigoAInvitar('');
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    } finally {
      setInvitando(false);
    }
  };

  const handleResponderInvitacion = async (idGrupo: string, aceptar: boolean) => {
    setSinConexion(false);
    try {
      await responderInvitacionGrupo(idGrupo, aceptar);
      setAviso(aceptar ? 'Invitación aceptada.' : 'Invitación rechazada.');
      await cargarDatos();
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    }
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-8 flex flex-col items-center">
      <div className="max-w-4xl w-full flex flex-col space-y-4">
        
        {/* Encabezado Principal */}
        <div className="flex justify-between items-center mb-2 shrink-0">
          <div className="flex items-center gap-3 relative">
            <div>
              <button
                onClick={() => {
                  setMenuAbierto(!menuAbierto);
                  if (menuAbierto) setSubnivelSocialAbierto(false);
                }}
                aria-label="Menú de navegación"
                className="text-slate-700 hover:text-slate-900 text-2xl font-bold p-1 transition cursor-pointer flex items-center justify-center leading-none focus:outline-none"
              >
                ☰
              </button>

              {menuAbierto && (
                <div className="absolute left-0 mt-2 w-52 bg-white border border-slate-200 rounded-xl shadow-lg py-1 z-50">
                  <Link href="/" onClick={() => setMenuAbierto(false)} className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition">
                    Mis Cuentas
                  </Link>
                  <Link href="/patrimonio" onClick={() => setMenuAbierto(false)} className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition">
                    Patrimonio
                  </Link>
                  <Link href="/tasas" onClick={() => setMenuAbierto(false)} className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition">
                    Tasas
                  </Link>

                  <button
                    onClick={() => setSubnivelSocialAbierto(!subnivelSocialAbierto)}
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center"
                  >
                    <span>Social</span>
                    <span className={`text-xs text-slate-400 transform transition-transform ${subnivelSocialAbierto ? 'rotate-90' : ''}`}>
                      ▶
                    </span>
                  </button>

                  {subnivelSocialAbierto && (
                    <div className="bg-white border-y border-slate-100 py-1">
                      <Link
                        href="/amigos"
                        onClick={() => {
                          setMenuAbierto(false);
                          setSubnivelSocialAbierto(false);
                        }}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:bg-slate-50 transition"
                      >
                        Amigos
                      </Link>
                      <div className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                        Grupos
                      </div>
                    </div>
                  )}

                  {!sesionActiva ? (
                    <Link
                      href="/login"
                      onClick={() => setMenuAbierto(false)}
                      className="block px-4 py-2.5 text-sm font-medium text-blue-600 hover:bg-slate-50 transition"
                    >
                      Iniciar sesión
                    </Link>
                  ) : (
                    <div>
                      <Link
                        href="/perfil"
                        onClick={() => setMenuAbierto(false)}
                        className="block px-4 py-2.5 text-sm font-medium text-blue-600 bg-white border-b border-slate-100 hover:bg-slate-50 transition truncate"
                      >
                        {usuario?.nombre_visible}
                      </Link>
                      <button
                        onClick={handleCerrarSesionManual}
                        className="w-full text-left px-4 py-2.5 text-sm font-medium text-rose-600 hover:bg-rose-50 transition cursor-pointer"
                      >
                        Cerrar sesión
                      </button>
                    </div>
                  )}
                </div>
              )}
            </div>

            <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">Grupos</h1>
          </div>

          {sesionActiva && !sinConexion && (
            <button
              onClick={() => setMostrarModalCrearGrupo(true)}
              className="bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 font-medium px-4 py-2.5 rounded-xl transition shadow-sm flex items-center gap-2 cursor-pointer text-sm"
            >
              <span className="text-lg leading-none">+</span> Nuevo grupo
            </button>
          )}
        </div>

        {/* Aviso si llega sin_conexion: true */}
        {sinConexion && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm mb-4 text-center">
            No hay conexión con el servidor.
          </div>
        )}

        {aviso && (
          <div className="bg-emerald-50 border border-emerald-200 text-emerald-800 p-3 rounded-xl text-sm mb-4 shadow-sm flex justify-between items-center">
            <span>{aviso}</span>
            <button onClick={() => setAviso(null)} className="font-bold cursor-pointer">✕</button>
          </div>
        )}

        {errorGeneral && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm mb-4 text-center">
            {errorGeneral}
          </div>
        )}

        {cargando ? (
          <div className="text-center py-12 text-slate-400 animate-pulse text-lg">Cargando sección de grupos...</div>
        ) : sinConexion ? null : !sesionActiva ? (
          /* Entrega 6: Sin sesión, invitar a iniciar sesión */
          <div className="bg-white border border-slate-200 rounded-2xl p-8 shadow-sm text-center max-w-md mx-auto w-full my-6">
            <h2 className="text-xl font-bold text-slate-900 mb-2">Inicia sesión para ver tus grupos</h2>
            <p className="text-sm text-slate-500 mb-6">
              Para crear grupos, aceptar invitaciones y compartir gastos necesitas tener una sesión activa.
            </p>
            <div className="flex flex-col sm:flex-row gap-3 justify-center">
              <Link
                href="/login"
                className="bg-blue-600 hover:bg-blue-500 text-white font-medium px-5 py-2.5 rounded-xl text-sm transition shadow-sm"
              >
                Iniciar sesión
              </Link>
              <Link
                href="/registro"
                className="bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium px-5 py-2.5 rounded-xl text-sm transition"
              >
                Crear cuenta
              </Link>
            </div>
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-12 gap-4 items-start">
            
            {/* Columna Izquierda: Mis Grupos e Invitaciones Pendientes */}
            <div className="md:col-span-5 flex flex-col space-y-4">
              
              {/* Lista de Grupos */}
              <div className="bg-white border border-slate-200 rounded-2xl p-4 shadow-sm flex flex-col">
                <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">Mis Grupos</h2>
                {grupos.length === 0 ? (
                  <p className="text-xs text-slate-400">No perteneces a ningún grupo aún.</p>
                ) : (
                  <div className="space-y-2 max-h-52 overflow-y-auto pr-1">
                    {grupos.map((grp) => (
                      <button
                        key={grp.id}
                        onClick={() => setGrupoActivoId(grp.id)}
                        className={`w-full text-left p-3 rounded-xl border transition cursor-pointer flex justify-between items-center ${
                          grupoActivoId === grp.id
                            ? 'bg-blue-50 border-blue-300 text-blue-900 font-bold shadow-xs'
                            : 'bg-slate-50 border-slate-200 text-slate-700 hover:bg-slate-100'
                        }`}
                      >
                        <span className="text-sm truncate">{grp.nombre}</span>
                        {grp.creador && (
                          <span className="text-[10px] bg-slate-200 text-slate-600 px-2 py-0.5 rounded-md font-normal shrink-0">
                            Admin: @{grp.creador}
                          </span>
                        )}
                      </button>
                    ))}
                  </div>
                )}
              </div>

              {/* Invitaciones Pendientes */}
              {invitacionesPendientes.length > 0 && (
                <div className="bg-white border border-slate-200 rounded-2xl p-4 shadow-sm flex flex-col">
                  <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                    Invitaciones a Grupos
                  </h2>
                  <div className="space-y-3">
                    {invitacionesPendientes.map((inv) => (
                      <div key={inv.id} className="flex justify-between items-center p-3 bg-slate-50 rounded-xl border border-slate-100">
                        <div>
                          <p className="font-semibold text-sm text-slate-900">{inv.nombre}</p>
                          {inv.creador && (
                            <p className="text-xs text-slate-400">Invita: <span className="text-slate-600 font-medium">@{inv.creador}</span></p>
                          )}
                        </div>
                        <div className="flex gap-1.5">
                          <button
                            onClick={() => handleResponderInvitacion(inv.id, true)}
                            className="bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium px-2.5 py-1.5 rounded-lg transition cursor-pointer"
                          >
                            Aceptar
                          </button>
                          <button
                            onClick={() => handleResponderInvitacion(inv.id, false)}
                            className="bg-rose-100 hover:bg-rose-200 text-rose-700 text-xs font-medium px-2.5 py-1.5 rounded-lg transition cursor-pointer"
                          >
                            Rechazar
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}

            </div>

            {/* Columna Derecha: Detalle del Grupo Activo */}
            <div className="md:col-span-7 flex flex-col space-y-4">
              {detalleGrupo ? (
                <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm space-y-5">
                  
                  {/* Cabecera del Grupo */}
                  <div className="flex justify-between items-start border-b border-slate-100 pb-3">
                    <div>
                      <div className="flex items-center gap-2">
                        <h2 className="text-xl font-bold text-slate-900">{detalleGrupo.grupo.nombre}</h2>
                        <span className="text-[10px] font-bold bg-slate-200 text-slate-700 px-2 py-0.5 rounded-md uppercase">
                          {detalleGrupo.grupo.moneda}
                        </span>
                      </div>
                      <p className="text-xs text-slate-500 mt-0.5">
                        {detalleGrupo.grupo.actividad_fecha} 
                      </p>
                      {detalleGrupo.grupo.descripcion && (
                        <p className="text-xs text-slate-400 italic mt-1">{detalleGrupo.grupo.descripcion}</p>
                      )}
                    </div>
                    <button
                      onClick={() => setMostrarModalGasto(true)}
                      className="bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 font-medium px-3 py-1.5 rounded-xl text-xs transition shadow-sm flex items-center gap-1.5 cursor-pointer"
                    >
                      <span>+</span> Nuevo Gasto
                    </button>
                  </div>

                  {/* Miembros & Formulario de Invitación */}
                  <div className="bg-slate-50 border border-slate-200 rounded-xl p-3.5">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-slate-700 mb-2.5">
                      Miembros ({detalleGrupo.miembros.length})
                    </h3>
                    <div className="flex flex-wrap gap-1.5 mb-3">
                      {detalleGrupo.miembros.map((m) => (
                        <span key={m} className="bg-white border border-slate-200 text-slate-800 text-xs px-2 py-0.5 rounded-lg font-medium shadow-2xs">
                          @{m} {m === detalleGrupo.grupo.creador && <span className="text-[10px] text-amber-600 font-bold">(Admin)</span>}
                        </span>
                      ))}
                    </div>

                    {/* Validación de Administrador / Creador */}
                    {usuario?.nombre_usuario === detalleGrupo.grupo.creador ? (
                      <form onSubmit={handleInvitarAmigo} className="flex gap-2 pt-2 border-t border-slate-200/60">
                        <select
                          value={amigoAInvitar}
                          onChange={(e) => setAmigoAInvitar(e.target.value)}
                          className="flex-1 bg-white border border-slate-300 rounded-xl px-2.5 py-1 text-xs text-slate-900 focus:outline-none"
                        >
                          <option value="">Seleccionar amigo a invitar...</option>
                          {misAmigos
                            .filter((a) => !detalleGrupo.miembros.includes(a.nombre_usuario))
                            .map((a) => (
                              <option key={a.id} value={a.nombre_usuario}>
                                {a.nombre_visible} (@{a.nombre_usuario})
                              </option>
                            ))}
                        </select>
                        <button
                          type="submit"
                          disabled={invitando || !amigoAInvitar}
                          className="bg-blue-600 hover:bg-blue-500 text-white px-3 py-1 rounded-xl text-xs font-medium cursor-pointer disabled:opacity-50"
                        >
                          Invitar
                        </button>
                      </form>
                    ) : (
                      <p className="text-xs text-slate-400">
                        No puedes invitar a otros al grupo por no ser administrador.
                      </p>
                    )}
                  </div>

                  {/* Balances */}
                  <div>
                    <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-2.5">Balances del Grupo</h3>
                    <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                      {detalleGrupo.balances.map((b) => {
                        const num = parseFloat(b.balance);
                        const esPositivo = num > 0;
                        const esCero = num === 0;
                        const simboloMoneda = obtenerSimboloMoneda(detalleGrupo.grupo.moneda);
                        return (
                          <div
                            key={b.usuario}
                            className={`p-2.5 rounded-xl border flex flex-col justify-between ${
                              esPositivo
                                ? 'bg-emerald-50 border-emerald-200 text-emerald-900'
                                : esCero
                                ? 'bg-slate-50 border-slate-200 text-slate-700'
                                : 'bg-rose-50 border-rose-200 text-rose-900'
                            }`}
                          >
                            <span className="text-xs font-medium truncate">@{b.usuario}</span>
                            <span className="text-base font-bold mt-1">
                              {esPositivo ? `+${simboloMoneda}${b.balance}` : esCero ? `${simboloMoneda}0.00` : `-${simboloMoneda}${Math.abs(num).toFixed(2)}`}
                            </span>
                          </div>
                        );
                      })}
                    </div>
                  </div>

                  {/* Historial de Gastos */}
                  <div>
                    <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-2.5">Gastos Registrados</h3>
                    {detalleGrupo.gastos.length === 0 ? (
                      <p className="text-xs text-slate-400 py-4 text-center">No hay gastos registrados en este grupo aún.</p>
                    ) : (
                      <div className="space-y-2.5">
                        {detalleGrupo.gastos.map((gst) => {
                          const simboloMoneda = obtenerSimboloMoneda(detalleGrupo.grupo.moneda);
                          return (
                            <div key={gst.id} className="bg-slate-50 border border-slate-200 rounded-xl p-3.5">
                              <div className="flex justify-between items-start mb-1.5">
                                <div>
                                  <h4 className="font-bold text-slate-900 text-sm">{gst.concepto}</h4>
                                  <p className="text-xs text-slate-400">
                                    Pagado por <span className="font-semibold text-slate-700">@{gst.pagador}</span> el {gst.fecha}
                                  </p>
                                </div>
                                <span className="font-extrabold text-sm text-slate-900">{simboloMoneda}{gst.monto}</span>
                              </div>

                              <div className="mt-2 pt-2 border-t border-slate-200/60 space-y-1">
                                <p className="text-[10px] font-bold uppercase tracking-wider text-slate-500">División:</p>
                                {gst.partes?.map((p) => (
                                  <div key={p.usuario} className="flex justify-between items-center text-xs text-slate-700">
                                    <span>@{p.usuario}</span>
                                    <span className="font-medium flex items-center gap-1.5">
                                      {simboloMoneda}{p.monto} 
                                      {p.con_residuo && (
                                        <span 
                                          title="incluye 0,01 de redondeo" 
                                          className="inline-flex items-center justify-center w-4 h-4 bg-amber-200 hover:bg-amber-100 text-amber-900 hover:text-amber-950 rounded-full text-[10px] font-bold cursor-default select-none transition-colors"
                                        >
                                          !
                                        </span>
                                      )}
                                    </span>
                                  </div>
                                ))}
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>

                </div>
              ) : (
                <div className="bg-white border border-slate-200 rounded-2xl p-12 text-center text-slate-400 text-sm">
                  Selecciona un grupo para ver sus detalles, balances y gastos.
                </div>
              )}
            </div>

          </div>
        )}

      </div>

      {/* Modal para Crear Grupo */}
      {mostrarModalCrearGrupo && (
        <FormularioGrupo
          onCerrar={() => setMostrarModalCrearGrupo(false)}
          onCreado={(nuevo) => {
            setMostrarModalCrearGrupo(false);
            setAviso(`Grupo "${nuevo.nombre}" creado exitosamente.`);
            cargarDatos();
            setGrupoActivoId(nuevo.id);
          }}
        />
      )}

      {/* Modal Nuevo gasto: vista previa local con el mismo crate de división que el servidor */}
      {mostrarModalGasto && detalleGrupo && (
        <FormularioGastoGrupo
          grupoId={detalleGrupo.grupo.id}
          miembros={detalleGrupo.miembros}
          usuarioActual={usuario?.nombre_usuario}
          onCerrar={() => setMostrarModalGasto(false)}
          onRegistrado={() => {
            setMostrarModalGasto(false);
            setAviso('Gasto registrado.');
            cargarDetalle(detalleGrupo.grupo.id);
          }}
        />
      )}
    </main>
  );
}
