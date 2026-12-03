'use client';

import { useState, useEffect } from 'react';
import Link from 'next/link';
import {
  estadoSesion,
  cerrarSesion,
  DatosUsuario,
} from '../../services/authService';
import {
  exportarLibro,
  formatearErrorLibro,
  ExportarLibroResponse,
} from '../../services/exporImporService';

import CaracterContraseñaConRetraso from '../../components/caracterContraseñaConRetraso';

export default function ExportarLibroPage() {
  // Menú hamburguesa y sesión (autónoma, sin bloquear exportación)
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(true);
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);

  // Estado del formulario de exportación
  const [ruta, setRuta] = useState('');
  const [cifrar, setCifrar] = useState(true);
  const [frase, setFrase] = useState('');
  const [confirmarFrase, setConfirmarFrase] = useState('');

  // Estados de ejecución, error y resultado
  const [exportando, setExportando] = useState(false);
  const [errorValidacion, setErrorValidacion] = useState<string | null>(null);
  const [errorContrato, setErrorContrato] = useState<string | null>(null);
  const [resultadoExportacion, setResultadoExportacion] =
    useState<ExportarLibroResponse | null>(null);
  const [rutaExportada, setRutaExportada] = useState<string | null>(null);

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
      setErrorValidacion('Debes indicar la ruta del archivo de exportación.');
      return false;
    }

    if (cifrar) {
      if (frase.length < 12) {
        setErrorValidacion(
          'La frase de cifrado debe tener al menos 12 caracteres.'
        );
        return false;
      }

      if (frase !== confirmarFrase) {
        setErrorValidacion(
          'Las dos frases ingresadas no coinciden. Revísalas antes de exportar.'
        );
        return false;
      }
    }

    return true;
  };

  const handleExportar = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorContrato(null);
    setResultadoExportacion(null);

    if (!validarFormulario()) return;

    setExportando(true);
    try {
      const resp = await exportarLibro({
        ruta: ruta.trim(),
        cifrar,
        frase: cifrar ? frase : undefined,
      });
      setResultadoExportacion(resp);
      setRutaExportada(ruta.trim());
      setFrase('');
      setConfirmarFrase('');
    } catch (err: any) {
      setErrorContrato(formatearErrorLibro(err));
    } finally {
      setExportando(false);
    }
  };

  const longitudFrase = frase.length;
  const cumpleLongitudMinima = longitudFrase >= 12;
  const frasesCoinciden = frase.length > 0 && frase === confirmarFrase;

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
                      <div className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                        Exportar libro
                      </div>
                      <Link
                        href="/importar"
                        onClick={() => setMenuAbierto(false)}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Importar una copia
                      </Link>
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
                Exportar libro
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

        {/* Confirmación de exportación */}
        {resultadoExportacion && (
          <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-700 mb-1">
                  Copia de seguridad generada
                </h2>
                <p className="text-sm font-semibold text-slate-900">
                  Se exportaron{' '}
                  <span className="font-extrabold">
                    {resultadoExportacion.eventos}
                  </span>{' '}
                  eventos del libro.
                </p>
                {rutaExportada && (
                  <p className="text-xs text-slate-500 mt-1 break-all">
                    Archivo: <span className="font-medium text-slate-700">{rutaExportada}</span>
                  </p>
                )}
              </div>
              <button
                onClick={() => setResultadoExportacion(null)}
                className="text-xs text-slate-400 hover:text-slate-700 font-bold cursor-pointer"
              >
                ✕
              </button>
            </div>
          </div>
        )}

        {/* Contenido principal */}
        <div className="grid grid-cols-1 md:grid-cols-12 gap-4 items-start">
          {/* Columna Izquierda: Formulario de exportación */}
          <div className="md:col-span-7 bg-white border border-slate-200 rounded-2xl p-5 shadow-sm">
            <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-4">
              Configuración de la copia
            </h2>

            <form onSubmit={handleExportar} className="space-y-4">
              {/* Ruta del archivo */}
              <div>
                <div className="flex items-center justify-between mb-1">
                  <label
                    htmlFor="ruta-exportacion"
                    className="text-xs font-medium text-slate-600"
                  >
                    Ruta del archivo de destino
                  </label>
                  
                </div>
                <input
                  id="ruta-exportacion"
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

              {/* Opción de cifrado vs sin cifrar */}
              <div className="bg-slate-50 border border-slate-200 rounded-xl p-3.5 space-y-2.5">
                <span className="text-xs font-bold uppercase tracking-wider text-slate-900 block">
                  Protección del archivo
                </span>

                <label className="flex items-start gap-2.5 cursor-pointer">
                  <input
                    type="radio"
                    name="modoCifrado"
                    checked={cifrar}
                    onChange={() => {
                      setCifrar(true);
                      setErrorValidacion(null);
                    }}
                    className="mt-1 cursor-pointer accent-blue-600"
                  />
                  <div>
                    <span className="text-sm font-semibold text-slate-900 block">
                      Cifrar copia de seguridad (recomendado)
                    </span>
                    <span className="text-xs text-slate-500">
                      Protege los eventos del libro con una frase de seguridad.
                    </span>
                  </div>
                </label>

                <label className="flex items-start gap-2.5 cursor-pointer pt-1 border-t border-slate-200/80">
                  <input
                    type="radio"
                    name="modoCifrado"
                    checked={!cifrar}
                    onChange={() => {
                      setCifrar(false);
                      setFrase('');
                      setConfirmarFrase('');
                      setErrorValidacion(null);
                    }}
                    className="mt-1 cursor-pointer accent-blue-600"
                  />
                  <div>
                    <span className="text-sm font-semibold text-slate-900 block">
                      Exportar sin cifrar (texto plano)
                    </span>
                    <span className="text-xs text-slate-500">
                      Guarda el encabezado y los eventos sin cifrado.
                    </span>
                  </div>
                </label>
              </div>

              {/* Campos de frase cuando está cifrado */}
              {cifrar ? (
                <div className="space-y-3 bg-slate-50 border border-slate-100 rounded-xl p-3.5">
                  <div className="bg-amber-50 border border-amber-200 text-amber-900 rounded-xl p-3 text-xs leading-relaxed">
                    <span className="font-bold block mb-0.5">
                      Advertencia importante
                    </span>
                    Si olvidas esta frase, la copia cifrada será{' '}
                    <span className="font-bold">irrecuperable</span>. No existe
                    forma de restaurarla sin la frase original.
                  </div>

                  <div>
                    <div className="flex justify-between items-center mb-1">
                      <label
                         htmlFor="frase-cifrado"
                         className="text-xs font-medium text-slate-600"
                      >
                         Frase de seguridad
                      </label>
                      <span
                         className={`text-xs font-medium ${
                           cumpleLongitudMinima ? 'text-emerald-700' : 'text-slate-600'
                         }`}
                       >
                         {longitudFrase}/12
                       </span>
                    </div>
                    <CaracterContraseñaConRetraso
                      id="frase-cifrado"
                      etiqueta=""
                      valor={frase}
                      required={cifrar}
                      placeholder="Escribe una frase de al menos 12 caracteres"
                      className="bg-white py-2"
                      onChange={(e) => {
                        setFrase(e.target.value);
                        setErrorValidacion(null);
                      }}
                    />
                  </div>

                  <div>
                    <CaracterContraseñaConRetraso
                      id="confirmar-frase-cifrado"
                      etiqueta="Repite la frase de seguridad"
                      valor={confirmarFrase}
                      required={cifrar}
                      placeholder="Vuelve a escribir la misma frase"
                      className="bg-white py-2"
                      error={
                        confirmarFrase.length > 0 && !frasesCoinciden
                          ? 'Las frases no coinciden todavía.'
                          : undefined
                      }
                      onChange={(e) => {
                        setConfirmarFrase(e.target.value);
                        setErrorValidacion(null);
                      }}
                    />
                  </div>
                </div>
              ) : (
                /* Advertencia clara al exportar sin cifrar */
                <div className="bg-amber-50 border border-amber-200 text-amber-900 rounded-xl p-3.5 text-xs leading-relaxed">
                  <span className="font-bold block mb-0.5">
                    Advertencia: archivo sin cifrar
                  </span>
                  Este archivo se guardará sin cifrado y cualquier persona con
                  acceso al archivo o a la carpeta podrá leer todos los eventos
                  del libro. Úsalo solo en un lugar seguro.
                </div>
              )}

              {/* Error de validación del formulario */}
              {errorValidacion && (
                <div className="bg-rose-50 border border-rose-200 text-rose-700 px-3.5 py-2.5 rounded-xl text-xs font-medium">
                  {errorValidacion}
                </div>
              )}

              {/* Botón de acción */}
              <div className="pt-1 flex justify-end">
                <button
                  type="submit"
                  disabled={exportando}
                  className="bg-blue-600 hover:bg-blue-500 disabled:opacity-50 text-white font-medium px-4 py-2.5 rounded-xl text-sm transition shadow-sm cursor-pointer"
                >
                  {exportando ? 'Exportando...' : 'Exportar libro'}
                </button>
              </div>
            </form>
          </div>

          {/* Columna Derecha: Qué incluye y recomendaciones */}
          <div className="md:col-span-5 flex flex-col space-y-4">
            <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm space-y-3">
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                Qué se exporta
              </h2>
              <p className="text-xs text-slate-600 leading-relaxed">
                Se exportan los eventos inmutables del libro en el formato de
                respaldo sin modificar tu libro local.
              </p>
              <div className="bg-slate-50 border border-slate-100 rounded-xl p-3 space-y-1.5 text-xs text-slate-700">
                <p className="font-semibold text-slate-900">No se incluye:</p>
                <p>• Tokens de sesión ni credenciales.</p>
                <p>• Frases de cifrado ni claves.</p>
                <p>• Configuración de cuenta por grupo.</p>
              </div>
            </div>

            <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm space-y-2">
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                Recomendación de frase
              </h2>
              <p className="text-xs text-slate-600 leading-relaxed">
                Usa al menos 12 caracteres (por ejemplo, una frase larga fácil de
                recordar) y guárdala en un gestor de contraseñas o nota segura.
              </p>
            </div>
          </div>
        </div>
      </div>
    </main>
  );
}
