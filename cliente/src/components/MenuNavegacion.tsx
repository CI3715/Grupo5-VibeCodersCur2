'use client';

import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { useEffect, useRef, useState } from 'react';
import { cerrarSesion, estadoSesion, type DatosUsuario } from '../services/authService';

// Menú ☰ de todas las pantallas (Entrega 10). Antes cada página tenía su
// copia; ahora una ruta nueva se agrega solo aquí.

interface Enlace {
  href: string;
  texto: string;
}

interface Seccion {
  clave: string;
  texto: string;
  enlaces: Enlace[];
}

const PRINCIPALES: Enlace[] = [
  { href: '/', texto: 'Mis Cuentas' },
  { href: '/patrimonio', texto: 'Patrimonio' },
  { href: '/tasas', texto: 'Tasas' },
  { href: '/categorias', texto: 'Categorías y subcategorías' },
  { href: '/gastoPorCategoria', texto: 'Gasto por Categoría' },
  { href: '/presupuestos', texto: 'Presupuestos' },
];

const SECCIONES: Seccion[] = [
  {
    clave: 'informes',
    texto: 'Informes',
    enlaces: [
      { href: '/informes/patrimonio', texto: 'Patrimonio y evolución' },
      { href: '/informes/gasto-categoria', texto: 'Gasto por categoría' },
      { href: '/informes/evolucion-mensual', texto: 'Evolución mensual' },
    ],
  },
  {
    clave: 'social',
    texto: 'Social',
    enlaces: [
      { href: '/amigos', texto: 'Amigos' },
      { href: '/grupos', texto: 'Grupos' },
    ],
  },
  {
    clave: 'respaldo',
    texto: 'Sincronización y copia de seguridad personal',
    enlaces: [
      { href: '/exportar', texto: 'Exportar libro' },
      { href: '/importar', texto: 'Importar una copia' },
      { href: '/sincronizacion', texto: 'Sincronización entre dispositivos' },
    ],
  },
];

const ACERCA: Enlace = { href: '/acerca', texto: 'Acerca de' };

/** "/categorias/" y "/categorias" son la misma pantalla. */
function normalizar(ruta: string | null): string {
  if (!ruta || ruta === '/') return '/';
  return ruta.replace(/\/+$/, '');
}

interface Props {
  /** Para las pantallas que también muestran algo distinto según la sesión. */
  onSesionCerrada?: () => void;
}

export default function MenuNavegacion({ onSesionCerrada }: Props) {
  const rutaActual = normalizar(usePathname());
  const [abierto, setAbierto] = useState(false);
  // La sección de la pantalla actual empieza abierta.
  const [seccionAbierta, setSeccionAbierta] = useState<string | null>(
    () => SECCIONES.find((s) => s.enlaces.some((e) => e.href === rutaActual))?.clave ?? null,
  );
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);
  const contenedor = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let vigente = true;
    estadoSesion()
      .then((res) => {
        if (!vigente) return;
        setSesionActiva(res.activa);
        setUsuario(res.usuario);
      })
      .catch(() => {
        if (!vigente) return;
        setSesionActiva(false);
        setUsuario(null);
      });
    return () => {
      vigente = false;
    };
  }, []);

  // Se cierra con Escape o al tocar fuera del menú.
  useEffect(() => {
    if (!abierto) return;
    const alTocar = (evento: PointerEvent) => {
      if (!contenedor.current?.contains(evento.target as Node)) setAbierto(false);
    };
    const alTeclear = (evento: KeyboardEvent) => {
      if (evento.key === 'Escape') setAbierto(false);
    };
    document.addEventListener('pointerdown', alTocar);
    document.addEventListener('keydown', alTeclear);
    return () => {
      document.removeEventListener('pointerdown', alTocar);
      document.removeEventListener('keydown', alTeclear);
    };
  }, [abierto]);

  const cerrar = () => setAbierto(false);

  const handleCerrarSesion = async () => {
    try {
      await cerrarSesion();
    } catch {
      // El estado local se limpia aunque falle el cierre en el servidor.
    }
    setSesionActiva(false);
    setUsuario(null);
    setAbierto(false);
    onSesionCerrada?.();
  };

  const claseEnlace = (href: string, sangria: boolean) => {
    const actual = href === rutaActual;
    return [
      'block pr-4 text-sm font-medium transition',
      sangria ? 'pl-8 py-2' : 'px-4 py-2.5',
      actual
        ? 'bg-slate-100 text-slate-900 font-semibold'
        : 'text-slate-700 hover:bg-slate-50 hover:text-slate-900',
    ].join(' ');
  };

  const enlace = ({ href, texto }: Enlace, sangria = false) => (
    <Link
      key={href}
      href={href}
      prefetch={false}
      onClick={cerrar}
      aria-current={href === rutaActual ? 'page' : undefined}
      className={claseEnlace(href, sangria)}
    >
      {texto}
    </Link>
  );

  return (
    <div ref={contenedor} className="relative">
      <button
        type="button"
        onClick={() => setAbierto(!abierto)}
        aria-label="Menú de navegación"
        aria-expanded={abierto}
        className="text-slate-700 hover:text-slate-900 text-2xl font-bold p-1 transition cursor-pointer flex items-center justify-center leading-none focus:outline-none"
      >
        ☰
      </button>

      {abierto && (
        <nav
          aria-label="Navegación principal"
          className="absolute left-0 mt-2 w-72 max-w-[calc(100vw-2rem)] max-h-[calc(100dvh-6rem)] overflow-y-auto bg-white border border-slate-200 rounded-xl shadow-lg py-1 z-50"
        >
          {PRINCIPALES.map((e) => enlace(e))}

          {SECCIONES.map((seccion) => {
            const desplegada = seccionAbierta === seccion.clave;
            return (
              <div key={seccion.clave}>
                <button
                  type="button"
                  onClick={() => setSeccionAbierta(desplegada ? null : seccion.clave)}
                  aria-expanded={desplegada}
                  className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center gap-2"
                >
                  <span className="leading-snug">{seccion.texto}</span>
                  <span
                    className={`text-xs text-slate-400 shrink-0 transform transition-transform ${
                      desplegada ? 'rotate-90' : ''
                    }`}
                  >
                    ▶
                  </span>
                </button>
                {desplegada && (
                  <div className="border-y border-slate-100 py-1">
                    {seccion.enlaces.map((e) => enlace(e, true))}
                  </div>
                )}
              </div>
            );
          })}

          {enlace(ACERCA)}

          {!sesionActiva ? (
            <Link
              href="/login"
              prefetch={false}
              onClick={cerrar}
              className="block px-4 py-2.5 text-sm font-medium text-blue-600 border-t border-slate-100 hover:bg-slate-50 transition"
            >
              Iniciar sesión
            </Link>
          ) : (
            <div className="border-t border-slate-100">
              <Link
                href="/perfil"
                prefetch={false}
                onClick={cerrar}
                aria-current={rutaActual === '/perfil' ? 'page' : undefined}
                className="block px-4 py-2.5 text-sm font-medium text-blue-600 hover:bg-slate-50 transition truncate"
              >
                {usuario?.nombre_visible}
              </Link>
              <button
                type="button"
                onClick={handleCerrarSesion}
                className="w-full text-left px-4 py-2.5 text-sm font-medium text-rose-600 hover:bg-rose-50 transition cursor-pointer"
              >
                Cerrar sesión
              </button>
            </div>
          )}
        </nav>
      )}
    </div>
  );
}
