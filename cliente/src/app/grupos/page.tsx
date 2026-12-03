'use client';

import { listen } from '@tauri-apps/api/event';
import { useState, useEffect, useCallback } from 'react';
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
import { obtenerCuentas, Cuenta } from '../../services/pingService';
import { elegirCategoriaGrupo, obtenerCategoriaGrupo } from '../../services/socialService';
import { listarCategorias, opcionesCategoria, type Categoria } from '../../services/categoriasService';
import {
  EstadoSincronizacion,
  PendienteAplicar,
  ItemColaGasto,
  obtenerCuentaGrupo,
  elegirCuentaDeGrupo,
  obtenerEstadoSincronizacion,
  ejecutarSincronizar,
  listarPendientesAplicar,
  listarColaGastos,
  reiniciarCursorDemo,
} from '../../services/registrarCuentGrupService';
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
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);
  
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);

  // Estados de datos de grupos
  const [grupos, setGrupos] = useState<GrupoResumen[]>([]);
  const [invitacionesPendientes, setInvitacionesPendientes] = useState<GrupoResumen[]>([]);
  const [grupoActivoId, setGrupoActivoId] = useState<string | null>(null);
  const [detalleGrupo, setDetalleGrupo] = useState<DetalleGrupo | null>(null);

  // Entrega 7: Cuenta por grupo, sincronización, pendientes y cola
  const [cuentasPersonales, setCuentasPersonales] = useState<Cuenta[]>([]);
  const [cuentaGrupoActual, setCuentaGrupoActual] = useState<string>('');
  const [guardandoCuentaGrupo, setGuardandoCuentaGrupo] = useState(false);
  
  const [categoriasGasto, setCategoriasGasto] = useState<Categoria[]>([]);
  const [categoriaGrupoActual, setCategoriaGrupoActual] = useState<string>('');
  const [guardandoCategoriaGrupo, setGuardandoCategoriaGrupo] = useState(false);

  const [sincronizando, setSincronizando] = useState(false);
  const [estadoSync, setEstadoSync] = useState<EstadoSincronizacion>({
    ultima_sincronizacion: null,
    pendientes: 0,
    en_cola: 0,
  });

  const [pendientes, setPendientes] = useState<PendienteAplicar[]>([]);
  const [colaGastos, setColaGastos] = useState<ItemColaGasto[]>([]);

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

  const obtenerValorCuenta = (cta: Cuenta, idx: number) => cta.id ?? `${cta.nombre}-${idx}`;

  const limpiarEstadoLocal = () => {
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
    setGrupos([]);
    setInvitacionesPendientes([]);
    setGrupoActivoId(null);
    setDetalleGrupo(null);
    setCuentasPersonales([]);
    setCuentaGrupoActual('');
    setPendientes([]);
    setColaGastos([]);
  };

  // Entrega 5: vencida: true llega una sola vez -> redirige con el aviso exacto
  const redirigirPorSesionVencida = useCallback(() => {
    limpiarEstadoLocal();
    localStorage.setItem('aviso_sesion', 'Tu sesión venció, inicia sesión de nuevo');
    router.push('/login');
  }, [router]);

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

  const manejarErrorContrato = async (err: any, setterMensaje?: (msg: string) => void) => {
    if (err?.sin_conexion || err?.error === 'sin_conexion') {
      setSinConexion(true);
      return;
    }

    if (err?.sesion_vencida) {
      redirigirPorSesionVencida();
      return;
    }
    
    if (err?.sin_sesion) {
      limpiarEstadoLocal();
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

  const cargarDatosEntrega7 = useCallback(async (idGrupoActivo?: string | null) => {
    const [resCuentas, sync, listaPendientes, listaCola, cuentaGuardada] = await Promise.all([
      obtenerCuentas().catch(() => ({ cuentas: [], subtotales: [] })),
      obtenerEstadoSincronizacion(),
      listarPendientesAplicar(),
      listarColaGastos(),
      idGrupoActivo ? obtenerCuentaGrupo(idGrupoActivo) : Promise.resolve(''),
    ]);

    setCuentasPersonales(resCuentas?.cuentas ?? []);
    setEstadoSync({
      ultima_sincronizacion: sync.ultima_sincronizacion ?? null,
      pendientes: sync.pendientes ?? listaPendientes.length,
      en_cola: sync.en_cola ?? listaCola.filter((i) => i.estado === 'pendiente').length,
    });
    setPendientes(listaPendientes);
    setColaGastos(listaCola);

    if (idGrupoActivo) {
      setCuentaGrupoActual(cuentaGuardada);
    }
  }, []);

  const cargarDetalle = useCallback(async (id: string) => {
    try {
      const detalle = await verGrupo(id);
      setDetalleGrupo(detalle);
      const cuentaGuardada = await obtenerCuentaGrupo(id);
      setCuentaGrupoActual(cuentaGuardada);
      setCategoriaGrupoActual(await obtenerCategoriaGrupo(id));
      
    } catch (err: any) {
      await manejarErrorContrato(err);
    }
  }, []);

  const cargarDatos = useCallback(async () => {
    try {
      const resGrupos = await listarGrupos();
      setGrupos(resGrupos.grupos);
      setInvitacionesPendientes(resGrupos.invitaciones_pendientes);
      
      const cats = await listarCategorias(false).catch(() => []);
      setCategoriasGasto(cats.filter((c) => c.tipo === 'gasto' && !c.archivada));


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
        const idObjetivo = !grupoActivoId || !existeActual ? resGrupos.grupos[0].id : grupoActivoId;
        setGrupoActivoId(idObjetivo);
        await cargarDetalle(idObjetivo);
        await cargarDatosEntrega7(idObjetivo);
      } else {
        setGrupoActivoId(null);
        setDetalleGrupo(null);
        setCuentaGrupoActual('');
        await cargarDatosEntrega7(null);
      }
    } catch (err: any) {
      await manejarErrorContrato(err);
    }
  }, [grupoActivoId, cargarDetalle, cargarDatosEntrega7]);

  useEffect(() => {
    const init = async () => {
      setCargando(true);
      setSinConexion(false);
      setErrorGeneral(null);

      try {
        const sesion = await estadoSesion();

        if (sesion.vencida) {
          redirigirPorSesionVencida();
          return;
        }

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
  }, [router, redirigirPorSesionVencida]);

  useEffect(() => {
    if (sesionActiva && grupoActivoId) {
      cargarDetalle(grupoActivoId);
    }
  }, [grupoActivoId, sesionActiva, cargarDetalle]);
  
  // Escucha cuando Rust sincroniza automáticamente en segundo plano
  useEffect(() => {
     if (!sesionActiva) return;
     
     if (typeof window === 'undefined' || !(window as any).__TAURI_INTERNALS__) return;

     const desuscribir = listen('sincronizacion', () => {
        cargarDatos();
     });

     return () => {
        desuscribir.then((fn) => fn());
     };
  }, [sesionActiva, cargarDatos]);

  // Con `desdeCero` (botón "Reiniciar cursor", Entrega 7 paso 3) vuelve a pedir
  // todo desde el cursor 0. Los eventos ya aplicados se ignoran y el libro no cambia.
  const handleSincronizar = async (desdeCero = false) => {
     setSincronizando(true);
     setSinConexion(false);
     setErrorGeneral(null);
     try {
       if (desdeCero) await reiniciarCursorDemo();
       const resultado = await ejecutarSincronizar();
       setEstadoSync((prev) => ({
         ...prev,
         ultima_sincronizacion: resultado?.ultima_sincronizacion ?? prev.ultima_sincronizacion,
         pendientes: resultado?.pendientes ?? prev.pendientes,
       }));
       await cargarDatos();
      setAviso(
        desdeCero
          ? 'Cursor reiniciado a cero y sincronización completada. Los gastos ya aplicados no se repiten.'
          : 'Sincronización completada.'
      );
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    } finally {
      setSincronizando(false);
    }
  };

  const handleCambiarCuentaGrupo = async (cuentaId: string) => {
    if (!detalleGrupo) return;
    const idGrupo = detalleGrupo.grupo.id;
    setGuardandoCuentaGrupo(true);
    try {
      await elegirCuentaDeGrupo(idGrupo, cuentaId, detalleGrupo.grupo.moneda);
      setCuentaGrupoActual(cuentaId);
      await cargarDatosEntrega7(idGrupo);
      await cargarDetalle(idGrupo);
      setAviso(
        cuentaId
          ? 'Cuenta del grupo actualizada. Las partes pendientes en esa moneda se aplicarán.'
          : 'Se quitó la cuenta asignada al grupo.'
      );
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    } finally {
      setGuardandoCuentaGrupo(false);
    }
  };
  
  const handleCambiarCategoriaGrupo = async (categoriaId: string) => {
     if (!detalleGrupo || !categoriaId) return;
     const idGrupo = detalleGrupo.grupo.id;
     setGuardandoCategoriaGrupo(true);
     try {
       await elegirCategoriaGrupo(idGrupo, categoriaId);
       setCategoriaGrupoActual(categoriaId);
       setGrupos((prev) =>
         prev.map((g) => (g.id === idGrupo ? { ...g, categoria_id: categoriaId } : g))
       );
       setAviso('Categoría del grupo actualizada para futuros gastos compartidos.');
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    } finally {
      setGuardandoCategoriaGrupo(false);
    }
  };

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

  // Solo cuentas activas y en la moneda del grupo
  const cuentasElegiblesGrupo = detalleGrupo
    ? cuentasPersonales.filter((c: any) => {
        const activa = c.activa !== false && c.estado !== 'archivada' && c.estado !== 'inactiva';
        return activa && c.moneda.toUpperCase() === detalleGrupo.grupo.moneda.toUpperCase();
      })
    : [];

  const pendientesGrupoActual = detalleGrupo
    ? pendientes.filter((p) => p.grupo_id === detalleGrupo.grupo.id)
    : pendientes;

  const obtenerNombreGrupo = (idGrupo: string) =>
    grupos.find((g) => g.id === idGrupo)?.nombre ?? 'Grupo';
   
  const obtenerMonedaGrupo = (idGrupo: string) =>
    grupos.find((g) => g.id === idGrupo)?.moneda ?? 'USD';

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-8 flex flex-col items-center">
      <div className="max-w-4xl w-full flex flex-col space-y-4">
        
        {/* Encabezado Principal */}
        <div className="flex flex-wrap justify-between items-center gap-3 mb-2 shrink-0">
          <div className="flex items-center gap-3 relative">
            {/* Menú Hamburguesa */}
            <div>
              <button
                onClick={() => {
                  setMenuAbierto(!menuAbierto);
                  if (menuAbierto) 
                  setSubnivelSocialAbierto(false);
                  setSubnivelRespaldoAbierto(false);
                }}
                aria-label="Menú de navegación"
                className="text-slate-700 hover:text-slate-900 text-2xl font-bold p-1 transition cursor-pointer flex items-center justify-center leading-none focus:outline-none"
              >
                ☰
              </button>

              {menuAbierto && (
                <div className="absolute left-0 mt-2 w-72 bg-white border border-slate-200 rounded-xl shadow-lg py-1 z-50">
                  <Link
                    href="/"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Mis Cuentas
                  </Link>
                  <Link
                    href="/patrimonio"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Patrimonio
                  </Link>
                  <Link
                    href="/tasas"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Tasas
                  </Link>
                  
                  {/* Nuevas rutas de la Entrega 9 */}
                  <Link
                    href="/categorias"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Categorías y subcategorías
                  </Link>
                  <Link
                    href="/gastoPorCategoria"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Gasto por Categoría
                  </Link>
                  <Link
                    href="/presupuestos"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Presupuestos
                  </Link>

                  {/* Sección Social (Entrega 6) */}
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
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Amigos
                      </Link>
                      <div className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                        Grupos
                      </div>
                    </div>
                  )}
                  
                  {/* Sección Sincronización y copia de seguridad personal */}
                 <button
                   onClick={() => setSubnivelRespaldoAbierto(!subnivelRespaldoAbierto)}
                   className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center gap-2"
                 >
                   <span className="leading-snug">Sincronización y copia de seguridad personal</span>
                   <span className={`text-xs text-slate-400 shrink-0 transform transition-transform ${subnivelRespaldoAbierto ? 'rotate-90' : ''}`}>
                                   ▶
                   </span>
                 </button>

                 {subnivelRespaldoAbierto && (
                    <div className="bg-white border-y border-slate-100 py-1">
                       <Link
                          href="/exportar"
                          onClick={() => {
                            setMenuAbierto(false);
                            setSubnivelRespaldoAbierto(false);
                          }}
                          className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                       >
                          Exportar libro
                       </Link>
                       <Link
                           href="/importar"
                           onClick={() => {
                             setMenuAbierto(false);
                             setSubnivelRespaldoAbierto(false);
                           }}
                           className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                         >
                           Importar una copia
                      </Link>
                      <Link
                         href="/sincronizacion"
                         onClick={() => {
                           setMenuAbierto(false);
                           setSubnivelRespaldoAbierto(false);
                         }}
                         className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                       >
                         Sincronización entre dispositivos
                       </Link>
                     </div>
                    )}

                  {/* Opciones de Autenticación Condicionales */}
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

          {/* Botón Sincronizar + Última sincronización + Nuevo grupo */}
          {sesionActiva && (
            <div className="flex flex-wrap items-center gap-2.5">
              <div className="text-right hidden sm:block">
                <p className="text-[11px] text-slate-400">Última sincronización</p>
                <p className="text-xs font-medium text-slate-600">
                  {estadoSync.ultima_sincronizacion ?? 'Aún no está sincronizado'}
                </p>
              </div>
              <button
                onClick={() => handleSincronizar()}
                disabled={sincronizando}
                className="bg-blue-600 hover:bg-blue-500 disabled:opacity-50 text-white font-medium px-3.5 py-2.5 rounded-xl transition shadow-sm text-sm cursor-pointer"
              >
                {sincronizando ? 'Sincronizando...' : 'Sincronizar'}
              </button>
              <button
                onClick={() => handleSincronizar(true)}
                disabled={sincronizando}
                title="Vuelve a pedir todos los cambios desde el principio. Los ya aplicados no se duplican."
                className="bg-white border border-slate-300 hover:bg-slate-50 disabled:opacity-50 text-slate-700 font-medium px-3.5 py-2.5 rounded-xl transition shadow-sm text-sm cursor-pointer"
              >
                Reiniciar cursor
              </button>
              <button
                onClick={() => setMostrarModalCrearGrupo(true)}
                className="bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 font-medium px-4 py-2.5 rounded-xl transition shadow-sm flex items-center gap-2 cursor-pointer text-sm"
              >
                <span className="text-lg leading-none">+</span> Nuevo grupo
              </button>
            </div>
          )}
        </div>

        {/* Aviso si no hay conexión  */}
        {sinConexion && (
          <div className="bg-amber-50 border border-amber-200 text-amber-800 p-3.5 rounded-xl text-sm flex justify-between items-center">
            <span>Sin conexión con el servidor. Puedes seguir operando localmente; los gastos se encolarán.</span>
            <button onClick={() => setSinConexion(false)} className="font-bold cursor-pointer">✕</button>
          </div>
        )}

        {aviso && (
          <div className="bg-emerald-50 border border-emerald-200 text-emerald-800 p-3 rounded-xl text-sm shadow-sm flex justify-between items-center">
            <span>{aviso}</span>
            <button onClick={() => setAviso(null)} className="font-bold cursor-pointer">✕</button>
          </div>
        )}

        {errorGeneral && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm text-center">
            {errorGeneral}
          </div>
        )}

        {cargando ? (
          <div className="text-center py-12 text-slate-400 animate-pulse text-lg">Cargando sección de grupos...</div>
        ) : !sesionActiva ? (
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
            
            {/* Columna Izquierda: Mis Grupos, Invitaciones y Cola sin conexión */}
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

              {/* Entrega 7: Cola de gastos sin conexión */}
              {colaGastos.length > 0 && (
                <div className="bg-white border border-slate-200 rounded-2xl p-4 shadow-sm flex flex-col space-y-2.5">
                  <div className="flex items-center justify-between">
                    <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                      Cola de envío sin conexión
                    </h2>
                    
                  </div>
                  <div className="space-y-2 max-h-64 overflow-y-auto pr-1">
                    {colaGastos.map((item) => (
                      <div
                        key={item.clave_idempotencia}
                        className="bg-slate-50 border border-slate-200 rounded-xl p-2.5 text-xs space-y-1.5"
                      >
                        <div className="flex items-center justify-between border-b border-slate-200/80 pb-1">
                          <span className="text-[10px] font-bold uppercase tracking-wide text-slate-400 truncate">
                            Grupo: {obtenerNombreGrupo(item.grupo_id)}
                          </span>
                          {item.estado === 'pendiente' && (
                            <span className="bg-amber-100 text-amber-800 px-2 py-0.5 rounded-full text-[10px] font-semibold shrink-0">
                              Pendiente de envío
                            </span>
                          )}
                          {item.estado === 'rechazado' && (
                            <span className="bg-rose-100 text-rose-800 px-2 py-0.5 rounded-full text-[10px] font-semibold shrink-0">
                              Rechazado
                            </span>
                          )}
                        </div>

                        <div className="flex justify-between items-center text-slate-500">
                          <span className="font-semibold truncate pr-2">{item.cuerpo.concepto}</span>
                          <span className="font-bold shrink-0">
                            {obtenerSimboloMoneda(obtenerMonedaGrupo(item.grupo_id))}{item.cuerpo.monto}
                          </span>
                        </div>

                        {item.estado === 'rechazado' && item.motivo_rechazo && (
                          <p className="text-[11px] text-rose-700 bg-rose-50 border border-rose-200 rounded-lg px-2 py-1">
                            Motivo de rechazo: {item.motivo_rechazo}
                          </p>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              )}

            </div>

            {/* Columna Derecha: Detalle del Grupo Activo */}
            <div className="md:col-span-7 flex flex-col space-y-4">
              {detalleGrupo ? (
                <div className="bg-white border border-slate-200 text-slate-900 rounded-2xl p-5 shadow-sm space-y-5">
                  
                {/* Cabecera del Grupo */}
		<div className="flex flex-wrap justify-between items-start gap-3 border-b border-slate-100 pb-4">
		  <div>
		    <div className="flex items-center gap-2">
		      <h2 className="text-xl font-bold text-slate-900">{detalleGrupo.grupo.nombre}</h2>
		      <span className="text-[10px] font-bold bg-slate-100 border border-slate-200 text-slate-700 px-2 py-0.5 rounded-md uppercase">
			{detalleGrupo.grupo.moneda}
		      </span>
		    </div>
		    <p className="text-xs text-slate-500 mt-0.5">
		      {detalleGrupo.grupo.actividad_fecha}
		    </p>
		    {detalleGrupo.grupo.descripcion && (
		      <p className="text-xs text-slate-600 italic mt-1">{detalleGrupo.grupo.descripcion}</p>
		    )}
		  </div>

		  {/* Botones de acción: Elegir cuenta  + Nuevo Gasto */}
		  <div className="flex flex-wrap items-center gap-2">
		    <div className="relative">
		      <select
			id="selector-cuenta-grupo"
			aria-label="Cuenta para este grupo"
			title={`Solo cuentas activas en ${detalleGrupo.grupo.moneda}`}
			disabled={guardandoCuentaGrupo}
			value={cuentaGrupoActual}
			onChange={(e) => handleCambiarCuentaGrupo(e.target.value)}
			className="appearance-none bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 font-medium pl-3 pr-7 py-1.5 rounded-xl text-xs transition shadow-sm cursor-pointer focus:outline-none disabled:opacity-50"
		      >
			{!cuentaGrupoActual && (
			  <option value="" disabled>
			    Elegir cuenta ({detalleGrupo.grupo.moneda})
			  </option>
			)}
			{cuentasElegiblesGrupo.map((cta, idx) => {
			  const valor = obtenerValorCuenta(cta, idx);
			  return (
			    <option key={valor} value={valor} className="bg-white text-slate-900">
			      {cta.nombre}
			    </option>
			  );
			})}
		      </select>
		      <span className="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 text-[10px] text-slate-500">
			▼
		      </span>
		    </div>
		    
		    {/* Nuevo selector de categoría de gasto */}
                   <div className="relative">
                     <select
                       id="selector-categoria-grupo"
                       aria-label="Categoría para gastos de este grupo"
                       title="Categoría de gasto para tu parte de futuros gastos compartidos"
                       disabled={guardandoCategoriaGrupo}
                       value={categoriaGrupoActual}
                       onChange={(e) => handleCambiarCategoriaGrupo(e.target.value)}
                       className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-xs font-medium text-slate-800 focus:outline-none focus:border-blue-500 cursor-pointer disabled:opacity-60"
                    >
                      <option value="">Categoría: Otros gastos (por defecto)</option>
                      {opcionesCategoria(categoriasGasto).map((cat) => (
                        <option key={cat.id} value={cat.id}>
                          {cat.etiqueta}
                        </option>
                    ))}
                  </select>
                </div>

		    <button
		      onClick={() => setMostrarModalGasto(true)}
		      className="bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 font-medium px-3 py-1.5 rounded-xl text-xs transition shadow-sm flex items-center gap-1.5 cursor-pointer"
		    >
		      <span>+</span> Nuevo Gasto
		    </button>
		  </div>
		</div>

                  {/* Entrega 7: Selector "Cuenta para este grupo" (solo activas en la moneda del grupo) */}

                  {pendientesGrupoActual.length > 0 && (
  <div className="bg-amber-50 border border-amber-200 text-amber-900 rounded-xl p-3.5 space-y-2 text-xs">
    <p className="font-bold">
      Aviso: tienes {pendientesGrupoActual.length} parte(s) pendiente(s) de aplicar
    </p>
    <div className="space-y-1.5">
      {pendientesGrupoActual.map((pend) => (
        <div
          key={pend.origen_id}
          className="bg-amber-50 border border-amber-200 rounded-lg px-3 py-2 flex justify-between items-center text-slate-800"
        >
          <div>
            <span className="font-semibold text-amber-900">{pend.datos.concepto}</span>
            <span className="text-amber-900 ml-2">{pend.datos.fecha}</span>
          </div>
          <span className="font-bold text-amber-900">
            {obtenerSimboloMoneda(pend.datos.moneda)}{pend.datos.monto}
          </span>
        </div>
      ))}
    </div>
    <p className="leading-relaxed pt-0.5">
      Elige cuenta para aplicar.
    </p>
  </div>
)}

                  {/* Miembros & Formulario de Invitación */}
                  <div className="bg-slate-50 border border-slate-100 rounded-xl p-3.5">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-2.5">
                      Miembros ({detalleGrupo.miembros.length})
                    </h3>
                    <div className="flex flex-wrap gap-1.5 mb-3">
                      {detalleGrupo.miembros.map((m) => (
                        <span key={m} className="bg-white border border-slate-200 text-slate-700 text-xs px-2.5 py-1 rounded-lg font-medium shadow-2xs">
                          @{m} {m === detalleGrupo.grupo.creador && <span className="text-[10px] text-blue-900 font-bold">(Admin)</span>}
                        </span>
                      ))}
                    </div>

                    {usuario?.nombre_usuario === detalleGrupo.grupo.creador ? (
                      <form onSubmit={handleInvitarAmigo} className="flex gap-2 pt-2.5 border-t border-slate-200/80">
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
                          className="bg-slate-900 hover:bg-slate-800 text-white px-3 py-1.5 rounded-xl text-xs font-medium cursor-pointer disabled:opacity-50 transition"
                        >
                          Invitar
                        </button>
                      </form>
                    ) : (
                      <p className="text-xs text-slate-500">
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
                                ? 'bg-blue-950/50 border-blue-800/40 text-blue-100'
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
                      <p className="text-xs text-blue-300/70 py-4 text-center">No hay gastos registrados en este grupo aún.</p>
                    ) : (
                      <div className="space-y-2.5">
                        {detalleGrupo.gastos.map((gst) => {
                          const simboloMoneda = obtenerSimboloMoneda(detalleGrupo.grupo.moneda);
                          return (
                            <div key={gst.id} className="bg-slate-50 border border-slate-100 rounded-xl p-3.5">
                              <div className="flex justify-between items-start mb-1.5">
                                <div>
                                  <h4 className="font-bold text-white text-sm">{gst.concepto}</h4>
                                  <p className="text-xs text-slate-500">
                                    Pagado por <span className="font-semibold text-white">@{gst.pagador}</span> el {gst.fecha}
                                  </p>
                                </div>
                                <span className="font-extrabold text-sm text-white">{simboloMoneda}{gst.monto}</span>
                              </div>

                              <div className="mt-2 pt-2 border-t border-slate-200/80 space-y-1">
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

      {/* Modal Nuevo gasto */}
      {mostrarModalGasto && detalleGrupo && (
        <FormularioGastoGrupo
          grupoId={detalleGrupo.grupo.id}
          miembros={detalleGrupo.miembros}
          usuarioActual={usuario?.nombre_usuario}
          onCerrar={() => setMostrarModalGasto(false)}
          onRegistrado={(gasto: any) => {
	     setMostrarModalGasto(false);
	     if (gasto?.pendiente_de_envio) {
		setSinConexion(true);
		setAviso('Sin conexión: gasto guardado en cola (pendiente de envío).');
	     } else {
		setAviso('Gasto registrado y sincronizado.');
	     }
             cargarDetalle(detalleGrupo.grupo.id);
	     cargarDatosEntrega7(detalleGrupo.grupo.id);
             }}
        />
      )}
    </main>
  );
}
