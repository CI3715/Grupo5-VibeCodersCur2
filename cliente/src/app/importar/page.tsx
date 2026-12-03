'use client';

import { useState, useEffect } from 'react';
import Link from 'next/link';
import {
  estadoSesion,
  cerrarSesion,
  DatosUsuario,
} from '../../services/authService';
import {
  importarLibro,
  formatearErrorLibro,
  ImportarLibroResponse,
} from '../../services/exporImporService';
import CaracterContraseñaConRetraso from '../../components/caracterContraseñaConRetraso';

export default function ImportarLibroPage() {
  // Menú hamburguesa y sesión (autónoma, sin bloquear importación)
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(true);
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);

  // Estado del formulario de importación
  const [ruta, setRuta] = useState('');
  const [requiereFrase, setRequiereFrase] = useState(true);
  const [frase, setFrase] = useState('');

  // Estados de ejecución, error y resultado
  const [importando, setImportando] = useState(false);
  const [errorValidacion, setErrorValidacion] = useState<string | null>(null);
  const [errorContrato, setErrorContrato] = useState<string | null>(null);
  const [resultadoImportacion, setResultadoImportacion] =
    useState<ImportarLibroResponse | null>(null);
  const [archivoImportado, setArchivoImportado] = useState<string | null>(null);

  useEffect(() => {
    let activo = true;

    async function cargarSesion() {
      try {
        const sesion = await estadoSesion();
        if (!activo) return;
        if (sesion.vencida) {
          setSesionActiva(false);
          setUsuario(null);
        } else {
          setSesionActiva(sesion.activa);
          setUsuario(sesion.usuario);
        }
      } catch {
        if (!activo) return;
        setSesionActiva(false);
        setUsuario(null);
      }
    }

    cargarSesion();
    return () => {
      activo = false;
    };
  }, []);

  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {
      // Ignorar si no hay sesión o el servidor no responde
    }
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
    setSubnivelRespaldoAbierto(false);
  };

  const validarFormulario = (): boolean => {
    setErrorValidacion(null);

    if (!ruta.trim()) {
      setErrorValidacion('Debes indicar la ruta del archivo a importar.');
      return false;
    }

    if (requiereFrase && !frase.trim()) {
      setErrorValidacion(
        'Ingresa la frase de seguridad si el archivo está cifrado.'
      );
      return false;
    }

    return true;
  };

  const handleImportar = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorContrato(null);
    setResultadoImportacion(null);

    if (!validarFormulario()) return;

    setImportando(true);
    try {
      const resp = await importarLibro({
        ruta: ruta.trim(),
        frase: frase ? frase : undefined,
      });
      setResultadoImportacion(resp);
      setArchivoImportado(ruta.trim());
      setFrase('');
    } catch (err: any) {
      setErrorContrato(formatearErrorLibro(err));
    } finally {
      setImportando(false);
    }
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-4xl w-full flex flex-col space-y-4">
        {/* Encabezado Principal con Menú Hamburguesa */}
        <div className="flex justify-between items-center mb-2 shrink-0">
          <div className="flex items-center gap-3 relative">
            <div>
              <button
                onClick={() => {
                  setMenuAbierto(!menuAbierto);
                  if (menuAbierto) {
                    setSubnivelSocialAbierto(false);
                  }
                }}
                aria-label="Menú de navegación"
                className="text-slate-700 hover:text-slate-900 text-2xl font-bold p-1 transition cursor-pointer flex items-center justify-center leading-none focus:outline-none"
              >
                ☰
              </button>

              {menuAbierto && (
                <div className="absolute left-0 mt-2 w-64 bg-white border border-slate-200 rounded-xl shadow-lg py-1 z-50">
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

                  {/* Sección Social */}
                  <button
                    onClick={() => setSubnivelSocialAbierto(!subnivelSocialAbierto)}
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center gap-2"
                  >
                    <span>Social</span>
                    <span
                      className={`text-xs text-slate-400 shrink-0 transform transition-transform ${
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
                    onClick={() =>
                      setSubnivelRespaldoAbierto(!subnivelRespaldoAbierto)
                    }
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
                        onClick={() => setMenuAbierto(false)}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Exportar libro
                      </Link>
                      <div className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                        Importar una copia
                      </div>
                      <Link
                        href="/sincronizacion"
                        onClick={() => setMenuAbierto(false)}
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

            <div>
              <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">
                Importar una copia
              </h1>
            </div>
          </div>
        </div>

        {/* Mensaje de error del contrato */}
        {errorContrato && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm shadow-sm flex justify-between items-center">
            <span>{errorContrato}</span>
            <button
              onClick={() => setErrorContrato(null)}
              className="font-bold cursor-pointer ml-3"
            >
              ✕
            </button>
          </div>
        )}

        {/* Resumen / Informe de la importación */}
        {resultadoImportacion && (
          <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm space-y-4">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-700 mb-1">
                  Importación completada
                </h2>
                {archivoImportado && (
                  <p className="text-xs text-slate-500 break-all">
                    Archivo:{' '}
                    <span className="font-medium text-slate-700">
                      {archivoImportado}
                    </span>
                  </p>
                )}
              </div>
              <button
                onClick={() => setResultadoImportacion(null)}
                className="text-xs text-slate-400 hover:text-slate-700 font-bold cursor-pointer"
              >
                ✕
              </button>
            </div>

            <div className="grid grid-cols-3 gap-3">
              <div className="bg-white border border border-emerald-200 shadow-xs rounded-xl p-3">
                <span className="text-xs font-medium text-emerald-700 block">
                  Eventos nuevos
                </span>
                <span className="text-xl font-extrabold text-emerald-800">
                  {resultadoImportacion.nuevos}
                </span>
              </div>
              <div className="bg-slate-50 border border-slate-200 rounded-xl p-3">
                <span className="text-xs font-medium text-slate-500 block">
                  Ya existentes
                </span>
                <span className="text-xl font-extrabold text-slate-900">
                  {resultadoImportacion.existentes}
                </span>
              </div>
              <div className="bg-white border border-rose-200 shadow-xs rounded-xl p-3">
                <span className="text-xs font-medium text-rose-700 block">
                  Rechazados
                </span>
                <span className="text-xl font-extrabold text-rose-800">
                  {resultadoImportacion.rechazados.length}
                </span>
              </div>
            </div>

            {resultadoImportacion.rechazados.length > 0 && (
              <div className="bg-amber-50 border border-amber-200 text-amber-900 rounded-xl p-3.5 space-y-2 text-xs">
                <p className="font-bold">
                  Eventos rechazados durante la importación:
                </p>
                <div className="space-y-1.5">
                  {resultadoImportacion.rechazados.map((item) => (
                    <div
                      key={item.id}
                      className="bg-white border border-amber-200/80 rounded-lg px-3 py-2 flex justify-between items-center gap-3 text-slate-800"
                    >
                      <span className="font-mono text-[11px] font-semibold text-slate-700">
                        {item.id}
                      </span>
                      <span className="text-slate-600 text-right">
                        {item.motivo}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        {/* Contenido principal */}
        <div className="grid grid-cols-1 md:grid-cols-12 gap-4 items-start">
          {/* Columna Izquierda: Formulario de importación */}
          <div className="md:col-span-7 bg-white border border-slate-200 rounded-2xl p-5 shadow-sm">
            <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-4">
              Archivo de copia de seguridad
            </h2>

            <form onSubmit={handleImportar} className="space-y-4">
              <div>
                <label
                  htmlFor="ruta-importacion"
                  className="block text-xs font-medium text-slate-600 mb-1"
                >
                  Ruta del archivo a importar
                </label>
                <input
                  id="ruta-importacion"
                  type="text"
                  value={ruta}
                  onChange={(e) => {
                    setRuta(e.target.value);
                    setErrorValidacion(null);
                  }}
                  placeholder="/ruta/respaldo-libro.ccl"
                  className="w-full bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500 focus:bg-white transition"
                />
              </div>

              <div className="bg-slate-50 border border-slate-200 rounded-xl p-3.5 space-y-2.5">
                <label className="flex items-start gap-2.5 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={requiereFrase}
                    onChange={(e) => {
                      setRequiereFrase(e.target.checked);
                      if (!e.target.checked) setFrase('');
                      setErrorValidacion(null);
                    }}
                    className="mt-0.5 cursor-pointer accent-blue-600"
                  />
                  <div>
                    <span className="text-sm font-semibold text-slate-900 block">
                      El archivo está cifrado con frase de seguridad
                    </span>
                    <span className="text-xs text-slate-500">
                      Desmárcalo solo si vas a importar un archivo sin cifrar.
                    </span>
                  </div>
                </label>

                {requiereFrase && (
                  <div className="pt-2 border-t border-slate-200/80">
                    <CaracterContraseñaConRetraso
                      id="frase-importacion"
                      etiqueta="Frase de seguridad"
                      valor={frase}
                      required={requiereFrase}
                      placeholder="Ingresa la frase con la que se cifró el archivo"
                      className="bg-white py-2"
                      onChange={(e) => {
                        setFrase(e.target.value);
                        setErrorValidacion(null);
                      }}
                    />
                  </div>
                )}
              </div>

              {errorValidacion && (
                <div className="bg-rose-50 border border-rose-200 text-rose-700 px-3.5 py-2.5 rounded-xl text-xs font-medium">
                  {errorValidacion}
                </div>
              )}

              <div className="pt-1 flex justify-end">
                <button
                  type="submit"
                  disabled={importando}
                  className="bg-blue-600 hover:bg-blue-500 disabled:opacity-50 text-white font-medium px-4 py-2.5 rounded-xl text-sm transition shadow-sm cursor-pointer"
                >
                  {importando ? 'Importando...' : 'Importar copia'}
                </button>
              </div>
            </form>
          </div>

          {/* Columna Derecha: Qué ocurre al importar */}
          <div className="md:col-span-5 flex flex-col space-y-4">
            <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm space-y-3">
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                Cómo se incorporan los eventos
              </h2>
              <p className="text-xs text-slate-600 leading-relaxed">
                Los eventos válidos que aún no estén en tu libro se agregan; los
                que ya existan se conservan sin duplicarse.
              </p>
              <div className="bg-slate-50 border border-slate-100 rounded-xl p-3 space-y-1.5 text-xs text-slate-700">
                <p className="font-semibold text-slate-900">
                  Al terminar verás:
                </p>
                <p>• Cuántos eventos nuevos se incorporaron.</p>
                <p>• Cuántos ya existían en tu libro.</p>
                <p>• Si algún evento fue rechazado y por qué.</p>
              </div>
            </div>
          </div>
        </div>
      </div>
    </main>
  );
}
