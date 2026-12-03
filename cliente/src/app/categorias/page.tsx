'use client';

import Link from 'next/link';
import { useCallback, useEffect, useMemo, useState } from 'react';
import FormularioCategoria from '../../components/FormularioCategoria';
import { Botones, ErrorGeneral, Modal } from '../../components/formulario';
import {
  archivarCategoria,
  eliminarCategoria,
  listarCategorias,
  renombrarCategoria,
  type Categoria,
  type ErrorCampo,
} from '../../services/categoriasService';
import { cerrarSesion, estadoSesion, type DatosUsuario } from '../../services/authService';

export default function CategoriasPage() {
  const [categorias, setCategorias] = useState<Categoria[]>([]);
  const [incluirArchivadas, setIncluirArchivadas] = useState(false);
  const [expandidas, setExpandidas] = useState<Record<string, boolean>>({});
  const [cargando, setCargando] = useState(true);
  const [errorGeneral, setErrorGeneral] = useState<string | undefined>(undefined);

  // Sesión para el menú
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);

  // Modal de creación (categoría raíz si categoriaPadre es null, subcategoría si tiene padre)
  const [modalCrear, setModalCrear] = useState<{
    abierto: boolean;
    padre: Categoria | null;
  }>({ abierto: false, padre: null });

  // Estado de edición inline para renombrar
  const [editandoId, setEditandoId] = useState<string | null>(null);
  const [nombreEditado, setNombreEditado] = useState('');
  const [errorRenombrar, setErrorRenombrar] = useState<string | null>(null);
  const [guardandoNombre, setGuardandoNombre] = useState(false);

  // Modal de eliminación / oferta de archivar
  const [categoriaObjetivo, setCategoriaObjetivo] = useState<Categoria | null>(null);
  const [errorEliminar, setErrorEliminar] = useState<ErrorCampo | null>(null);
  const [procesandoEliminar, setProcesandoEliminar] = useState(false);

  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);

  const cargarCategorias = useCallback(async () => {
    setCargando(true);
    setErrorGeneral(undefined);
    try {
      const lista = await listarCategorias(incluirArchivadas);
      setCategorias(lista);
      setExpandidas((prev) => {
        const siguiente = { ...prev };
        for (const cat of lista) {
          if (cat.padre_id === null && siguiente[cat.id] === undefined) {
            siguiente[cat.id] = true;
          }
        }
        return siguiente;
      });
    } catch (err) {
      const e = err as ErrorCampo;
      setErrorGeneral(e?.mensaje ?? 'No se pudieron cargar las categorías.');
    } finally {
      setCargando(false);
    }
  }, [incluirArchivadas]);

  useEffect(() => {
    cargarCategorias();
  }, [cargarCategorias]);

  useEffect(() => {
    let activo = true;
    estadoSesion()
      .then((res) => {
        if (!activo) return;
        setSesionActiva(res.activa);
        setUsuario(res.usuario);
      })
      .catch(() => {
        if (!activo) return;
        setSesionActiva(false);
        setUsuario(null);
      });
    return () => {
      activo = false;
    };
  }, []);

  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {
      // Limpiar estado local aunque falle el cierre en sesión
    }
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
    setSubnivelRespaldoAbierto(false);
  };

  const arbol = useMemo(() => {
    const padres = categorias.filter((c) => c.padre_id === null);
    return padres.map((padre) => ({
      ...padre,
      subcategorias: categorias.filter((c) => c.padre_id === padre.id),
    }));
  }, [categorias]);

  const hayDuplicadas = useMemo(
    () => categorias.some((c) => c.duplicada && !c.archivada),
    [categorias],
  );

  const alternarExpandida = (id: string) => {
    setExpandidas((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const empezarRenombrar = (cat: Categoria) => {
    setEditandoId(cat.id);
    setNombreEditado(cat.nombre);
    setErrorRenombrar(null);
  };

  const cancelarRenombrar = () => {
    setEditandoId(null);
    setNombreEditado('');
    setErrorRenombrar(null);
  };

  const confirmarRenombrar = async (id: string) => {
    setErrorRenombrar(null);
    setGuardandoNombre(true);
    try {
      await renombrarCategoria({ id, nombre: nombreEditado.trim() });
      setEditandoId(null);
      await cargarCategorias();
    } catch (err) {
      const e = err as ErrorCampo;
      setErrorRenombrar(e?.mensaje ?? 'No se pudo renombrar la categoría.');
    } finally {
      setGuardandoNombre(false);
    }
  };

  const handleArchivar = async (id: string) => {
    setErrorGeneral(undefined);
    setProcesandoEliminar(true);
    try {
      await archivarCategoria(id);
      setCategoriaObjetivo(null);
      setErrorEliminar(null);
      await cargarCategorias();
    } catch (err) {
      const e = err as ErrorCampo;
      setErrorGeneral(e?.mensaje ?? 'No se pudo archivar la categoría.');
    } finally {
      setProcesandoEliminar(false);
    }
  };

  const abrirModalEliminar = (cat: Categoria) => {
    setErrorEliminar(null);
    setCategoriaObjetivo(cat);
  };

  const handleConfirmarEliminar = async () => {
    if (!categoriaObjetivo) return;
    setErrorEliminar(null);
    setProcesandoEliminar(true);
    try {
      await eliminarCategoria(categoriaObjetivo.id);
      setCategoriaObjetivo(null);
      await cargarCategorias();
    } catch (err) {
      setErrorEliminar(err as ErrorCampo);
    } finally {
      setProcesandoEliminar(false);
    }
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-10">
      <div className="max-w-3xl mx-auto space-y-5">
        {/* Cabecera */}
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            {/* Menú Hamburguesa */}
            <div className="relative">
              <button
                type="button"
                onClick={() => {
                  const siguiente = !menuAbierto;
                  setMenuAbierto(siguiente);
                  if (!siguiente) {
                    setSubnivelSocialAbierto(false);
                    setSubnivelRespaldoAbierto(false);
                  }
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
                  <div className="block px-4 py-2.5 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                    Categorías y subcategorías
                  </div>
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
                    type="button"
                    onClick={() => setSubnivelSocialAbierto(!subnivelSocialAbierto)}
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center"
                  >
                    <span>Social</span>
                    <span
                      className={`text-xs text-slate-400 transform transition-transform ${
                        subnivelSocialAbierto ? 'rotate-90' : ''
                      }`}
                    >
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
                      <Link
                        href="/grupos"
                        onClick={() => {
                          setMenuAbierto(false);
                          setSubnivelSocialAbierto(false);
                        }}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Grupos
                      </Link>
                    </div>
                  )}

                  {/* Sección Sincronización y copia de seguridad personal */}
                  <button
                    type="button"
                    onClick={() => setSubnivelRespaldoAbierto(!subnivelRespaldoAbierto)}
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center gap-2"
                  >
                    <span className="leading-snug">
                      Sincronización y copia de seguridad personal
                    </span>
                    <span
                      className={`text-xs text-slate-400 shrink-0 transform transition-transform ${
                        subnivelRespaldoAbierto ? 'rotate-90' : ''
                      }`}
                    >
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
                        type="button"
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

            <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">
              Categorías y subcategorías
            </h1>
          </div>

          <div className="flex items-center gap-4">
            <label className="inline-flex items-center gap-2 text-sm text-slate-600 cursor-pointer select-none">
               <input
                 type="checkbox"
                 checked={incluirArchivadas}
                 onChange={(e) => setIncluirArchivadas(e.target.checked)}
                 className="w-4 h-4 rounded border-slate-300 accent-blue-600 focus:ring-blue-500 cursor-pointer"
              />
              Mostrar archivadas
            </label>
            
            <button
              type="button"
              onClick={() => setModalCrear({ abierto: true, padre: null })}
              className="bg-white hover:bg-slate-50 text-slate-800 font-medium text-sm px-4 py-2.5 rounded-xl border border-slate-200 shadow-sm transition flex items-center gap-2 cursor-pointer"
            >
              <span className="text-lg leading-none">+</span> Nueva categoría
            </button>

          </div>
        </div>

        <ErrorGeneral mensaje={errorGeneral} />

        {/* Aviso de duplicadas tras sincronización */}
        {hayDuplicadas && (
          <div className="rounded-xl bg-amber-50 border border-amber-200 px-4 py-3 text-sm text-amber-900">
            <p className="font-bold block mb-0.5">Hay categorías duplicadas tras sincronizar</p>
            <p className="text-amber-800 mt-0.5">
              Se conservan ambas para no perder historial ni fusionar datos por error. Revisa las
              etiquetadas como <strong>Duplicada</strong> y archiva la que no quieras conservar.
            </p>
          </div>
        )}

        {/* Listado en árbol de dos niveles */}
        {cargando ? (
          <div className="rounded-xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
            Cargando categorías...
          </div>
        ) : arbol.length === 0 ? (
          <div className="rounded-xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
            No hay categorías registradas todavía.
          </div>
        ) : (
          <div className="space-y-3">
            {arbol.map((padre) => {
              const estaExpandida = !!expandidas[padre.id];

              return (
                <div
                  key={padre.id}
                  className={`rounded-2xl border bg-white transition ${
                    padre.archivada
                      ? 'border-slate-200/80 opacity-65'
                      : padre.duplicada
                      ? 'border-amber-400'
                      : 'border-slate-200'
                  }`}
                >
                  {/* Fila de categoría padre */}
                  <div className="p-4 flex flex-wrap items-center justify-between gap-3">
                    <div className="flex items-center gap-2.5 min-w-0 flex-1">
                      <button
                        type="button"
                        onClick={() => alternarExpandida(padre.id)}
                        aria-label={estaExpandida ? 'Ocultar subcategorías' : 'Mostrar subcategorías'}
                        className="w-7 h-7 rounded-lg hover:bg-slate-100 text-slate-500 text-xs flex items-center justify-center cursor-pointer"
                      >
                        {estaExpandida ? '▼' : '▶'}
                      </button>

                      {editandoId === padre.id ? (
                        <div className="flex-1 max-w-md space-y-1">
                          <div className="flex items-center gap-2">
                            <input
                              type="text"
                              autoFocus
                              value={nombreEditado}
                              onChange={(e) => setNombreEditado(e.target.value)}
                              onKeyDown={(e) => {
                                if (e.key === 'Enter') confirmarRenombrar(padre.id);
                                if (e.key === 'Escape') cancelarRenombrar();
                              }}
                              className="flex-1 px-3 py-1.5 rounded-lg border border-slate-300 text-sm text-slate-800 focus:outline-none focus:border-slate-500"
                            />
                            <button
                              type="button"
                              disabled={guardandoNombre}
                              onClick={() => confirmarRenombrar(padre.id)}
                              className="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white text-xs font-medium cursor-pointer disabled:opacity-50"
                            >
                              Guardar
                            </button>
                            <button
                              type="button"
                              onClick={cancelarRenombrar}
                              className="px-3 py-1.5 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-700 text-xs cursor-pointer"
                            >
                              Cancelar
                            </button>
                          </div>
                          {errorRenombrar && (
                            <p className="text-xs text-rose-600">{errorRenombrar}</p>
                          )}
                        </div>
                      ) : (
                        <div className="flex items-center gap-2 flex-wrap">
                          <span className="font-semibold text-slate-800">{padre.nombre}</span>

                          <span
                            className={`text-xs px-2.5 py-0.5 rounded-full font-medium ${
                              padre.tipo === 'ingreso'
                                ? 'bg-emerald-50 text-emerald-700 border border-emerald-200'
                                : 'bg-rose-50 text-rose-700 border border-rose-200'
                            }`}
                          >
                            {padre.tipo === 'ingreso' ? 'Ingreso' : 'Gasto'}
                          </span>

                          {padre.duplicada && (
                            <span className="text-xs px-2.5 py-0.5 rounded-full font-medium bg-amber-100 text-amber-800 border border-amber-300">
                              Duplicada
                            </span>
                          )}

                          {padre.archivada && (
                            <span className="text-xs px-2.5 py-0.5 rounded-full font-medium bg-slate-100 text-slate-500">
                              Archivada
                            </span>
                          )}

                          <span className="text-xs text-slate-400">
                            ({padre.subcategorias.length}{' '}
                            {padre.subcategorias.length === 1 ? 'subcategoría' : 'subcategorías'})
                          </span>
                        </div>
                      )}
                    </div>

                    {/* Acciones de categoría padre */}
                    {!padre.archivada && editandoId !== padre.id && (
                      <div className="flex items-center gap-2 text-xs">
                        <button
                          type="button"
                          onClick={() => setModalCrear({ abierto: true, padre })}
                          className="px-3 py-1.5 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium transition cursor-pointer"
                        >
                          + Subcategoría
                        </button>
                        <button
                          type="button"
                          onClick={() => empezarRenombrar(padre)}
                          className="px-3 py-1.5 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-700 transition cursor-pointer"
                        >
                          Renombrar
                        </button>
                        <button
                          type="button"
                          onClick={() => handleArchivar(padre.id)}
                          className="px-3 py-1.5 rounded-lg bg-amber-50 hover:bg-amber-100 text-amber-800 border border-amber-200 transition cursor-pointer"
                        >
                          Archivar
                        </button>
                        <button
                          type="button"
                          onClick={() => abrirModalEliminar(padre)}
                          className="bg-rose-100 hover:bg-rose-200 text-rose-700 text-xs font-medium px-3 py-1.5 rounded-lg transition cursor-pointer"
                        >
                          Eliminar
                        </button>
                      </div>
                    )}
                  </div>

                  {/* Subcategorías (nivel 2) */}
                  {estaExpandida && padre.subcategorias.length > 0 && (
                    <div className="border-t border-slate-100 bg-slate-50/70 px-4 py-2.5 space-y-1.5 rounded-b-2xl">
                      {padre.subcategorias.map((sub) => (
                        <div
                          key={sub.id}
                          className="pl-8 pr-2 py-2 rounded-xl flex flex-wrap items-center justify-between gap-2 hover:bg-white transition"
                            
                        >
                          <div className="flex items-center gap-2 min-w-0 flex-1">
                            
                            {editandoId === sub.id ? (
                              <div className="flex-1 max-w-md space-y-1">
                                <div className="flex items-center gap-2">
                                  <input
                                    type="text"
                                    autoFocus
                                    value={nombreEditado}
                                    onChange={(e) => setNombreEditado(e.target.value)}
                                    onKeyDown={(e) => {
                                      if (e.key === 'Enter') confirmarRenombrar(sub.id);
                                      if (e.key === 'Escape') cancelarRenombrar();
                                    }}
                                    className="flex-1 px-2.5 py-1 rounded-lg border border-slate-300 text-sm text-slate-800 bg-white focus:outline-none focus:border-slate-500"
                                  />
                                  <button
                                    type="button"
                                    disabled={guardandoNombre}
                                    onClick={() => confirmarRenombrar(sub.id)}
                                    className="px-2.5 py-1 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white text-xs font-medium cursor-pointer disabled:opacity-50"
                                  >
                                    Guardar
                                  </button>
                                  <button
                                    type="button"
                                    onClick={cancelarRenombrar}
                                    className="px-2.5 py-1 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-700 text-xs cursor-pointer"
                                  >
                                    Cancelar
                                  </button>
                                </div>
                                {errorRenombrar && (
                                  <p className="text-xs text-rose-600">{errorRenombrar}</p>
                                )}
                              </div>
                            ) : (
                              <div className="flex items-center gap-2 flex-wrap">
                                <span
                                  className={`text-sm ${
                                    sub.archivada
                                      ? 'line-through text-slate-400'
                                      : 'text-slate-700 font-medium'
                                  }`}
                                >
                                  {sub.nombre}
                                </span>

                                {sub.duplicada && (
                                  <span className="text-xs px-2 py-0.5 rounded-full font-medium bg-amber-100 text-amber-800 border border-amber-300">
                                    Duplicada
                                  </span>
                                )}

                                {sub.archivada && (
                                  <span className="text-xs px-2 py-0.5 rounded-full font-medium bg-slate-200/80 text-slate-600">
                                    Archivada
                                  </span>
                                )}
                              </div>
                            )}
                          </div>

                          {!sub.archivada && editandoId !== sub.id && (
                            <div className="flex items-center gap-1.5 text-xs">
                              <button
                                type="button"
                                onClick={() => empezarRenombrar(sub)}
                                className="px-2.5 py-1 rounded-lg hover:bg-slate-100 text-slate-600 transition cursor-pointer"
                              >
                                Renombrar
                              </button>
                              <button
                                type="button"
                                onClick={() => handleArchivar(sub.id)}
                                className="px-2.5 py-1 rounded-lg hover:bg-amber-50 text-amber-800 transition cursor-pointer"
                              >
                                Archivar
                              </button>
                              <button
                                type="button"
                                onClick={() => abrirModalEliminar(sub)}
                                className="px-2.5 py-1 rounded-lg hover:bg-rose-50 text-rose-700 transition cursor-pointer"
                              >
                                Eliminar
                              </button>
                            </div>
                          )}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}

        {/* Modal para crear categoría principal o subcategoría */}
        {modalCrear.abierto && (
          <FormularioCategoria
            categoriaPadre={modalCrear.padre}
            onCerrar={() => setModalCrear({ abierto: false, padre: null })}
            onCreada={async () => {
              const padreId = modalCrear.padre?.id;
              setModalCrear({ abierto: false, padre: null });
              if (padreId) {
                setExpandidas((prev) => ({ ...prev, [padreId]: true }));
              }
              await cargarCategorias();
            }}
          />
        )}

        {/* Modal para eliminar o archivar si tiene historial */}
        {categoriaObjetivo && (
          <Modal titulo={`Eliminar «${categoriaObjetivo.nombre}»`}>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (errorEliminar?.ofrecer_archivar) {
                  handleArchivar(categoriaObjetivo.id);
                } else {
                  handleConfirmarEliminar();
                }
              }}
              className="space-y-4"
            >
              {!errorEliminar ? (
                <p className="text-sm text-slate-600">
                  Solo puedes eliminar una categoría si nunca tuvo movimientos ni presupuestos
                  asociados. ¿Deseas eliminarla?
                </p>
              ) : (
                <div className="rounded-xl bg-amber-50 border border-amber-300 p-3.5 space-y-1.5 text-sm text-amber-950">
                  <p className="font-semibold">No se puede eliminar</p>
                  <p className="text-amber-900">{errorEliminar.mensaje}</p>
                  {errorEliminar.ofrecer_archivar && (
                    <p className="text-xs text-amber-800 pt-1">
                      Al archivarla dejará de mostrarse para nuevos movimientos y sugerencias, pero
                      seguirá apareciendo en tus informes pasados.
                    </p>
                  )}
                </div>
              )}

              <Botones
                onCancelar={() => {
                  setCategoriaObjetivo(null);
                  setErrorEliminar(null);
                }}
                textoConfirmar={
                  errorEliminar?.ofrecer_archivar ? 'Archivar categoría' : 'Eliminar'
                }
                enviando={procesandoEliminar}
                peligro={!errorEliminar?.ofrecer_archivar}
              />
            </form>
          </Modal>
        )}
      </div>
    </main>
  );
}
