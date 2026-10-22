'use client';

import type { ReactNode } from 'react';

// Piezas comunes de los formularios: mismo estilo que el modal de
// "Crear Nueva Cuenta" de page.tsx.

export function claseControl(error?: string): string {
  return `w-full bg-slate-50 border rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none transition ${
    error ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300 focus:border-blue-500 focus:bg-white'
  }`;
}

export function Modal({
  titulo,
  encima = false,
  children,
}: {
  titulo: string;
  /** Para un modal abierto desde otro (por ejemplo, crear categoría desde el formulario de movimiento). */
  encima?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={titulo}
      className={`fixed inset-0 bg-slate-900/40 backdrop-blur-xs flex items-center justify-center p-4 ${
        encima ? 'z-[60]' : 'z-50'
      }`}
    >
      <div className="bg-white border border-slate-200 rounded-2xl p-6 max-w-md w-full shadow-xl max-h-full overflow-y-auto">
        <h2 className="text-xl font-bold mb-4 text-slate-900">{titulo}</h2>
        {children}
      </div>
    </div>
  );
}

export function Campo({
  etiqueta,
  error,
  htmlFor,
  children,
}: {
  etiqueta: string;
  error?: string;
  htmlFor?: string;
  children: ReactNode;
}) {
  return (
    <div>
      <label htmlFor={htmlFor} className="block text-xs font-medium text-slate-500 mb-1">
        {etiqueta}
      </label>
      {children}
      {error && <span className="text-xs text-rose-600 mt-1 block font-medium">{error}</span>}
    </div>
  );
}

export function ErrorGeneral({ mensaje }: { mensaje?: string }) {
  if (!mensaje) return null;
  return (
    <div className="bg-rose-50 border border-rose-200 text-rose-700 p-3 rounded-xl text-sm mb-4">{mensaje}</div>
  );
}

export function AvisoSaldoNegativo({ children }: { children: ReactNode }) {
  return (
    <div className="bg-amber-50 border border-amber-300 text-amber-800 p-3 rounded-xl text-sm">{children}</div>
  );
}

export function Botones({
  onCancelar,
  textoConfirmar,
  enviando,
  peligro = false,
}: {
  onCancelar: () => void;
  textoConfirmar: string;
  enviando: boolean;
  /** Botón ámbar para confirmar pese al aviso de saldo negativo. */
  peligro?: boolean;
}) {
  return (
    <div className="flex justify-end space-x-3 pt-4 border-t border-slate-100">
      <button
        type="button"
        onClick={onCancelar}
        className="px-4 py-2 bg-slate-100 hover:bg-slate-200 text-slate-700 rounded-xl text-sm font-medium transition cursor-pointer"
      >
        Cancelar
      </button>
      <button
        type="submit"
        disabled={enviando}
        className={`px-5 py-2 text-white rounded-xl text-sm font-medium transition shadow-sm cursor-pointer disabled:opacity-60 disabled:cursor-wait ${
          peligro
            ? 'bg-amber-600 hover:bg-amber-500 shadow-amber-500/20'
            : 'bg-blue-600 hover:bg-blue-500 shadow-blue-500/20'
        }`}
      >
        {enviando ? 'Guardando…' : textoConfirmar}
      </button>
    </div>
  );
}
