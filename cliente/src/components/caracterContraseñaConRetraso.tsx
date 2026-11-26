'use client';

import { useState, useEffect, useRef } from 'react';

interface Props {
  id?: string;
  etiqueta?: string;
  valor: string;
  onChange: (e: React.ChangeEvent<HTMLInputElement>) => void;
  error?: string;
  placeholder?: string;
  className?: string;
  required?: boolean;
}

export default function CaracterContraseñaConRetraso({
  id = 'contrasena',
  etiqueta = 'Contraseña',
  valor,
  onChange,
  error,
  placeholder = '••••••••••',
  className = '',
  required = true,
}: Props) {
  const [indiceVisible, setIndiceVisible] = useState<number | null>(null);
  const timeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  // Limpiar el temporizador si el componente se desmonta o si se vacía el valor
  useEffect(() => {
    if (valor === '') {
      setIndiceVisible(null);
      if (timeoutRef.current) clearTimeout(timeoutRef.current);
    }
  }, [valor]);

  useEffect(() => {
    return () => {
      if (timeoutRef.current) clearTimeout(timeoutRef.current);
    };
  }, []);

  // Construimos lo que se ve en pantalla a partir de `valor` real y `indiceVisible`
  const textoVisible = valor
    .split('')
    .map((char, idx) => (idx === indiceVisible ? char : '•'))
    .join('');

  const dispararOnChange = (valorReal: string) => {
    const event = {
      target: {
        name: id,
        value: valorReal,
      },
    } as unknown as React.ChangeEvent<HTMLInputElement>;
    onChange(event);
  };

  const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const entrada = e.target.value;
    const cursorPos = e.target.selectionStart ?? entrada.length;

    if (timeoutRef.current) clearTimeout(timeoutRef.current);

    const diff = entrada.length - valor.length;

    // 1. Se borró uno o más caracteres (en cualquier posición, incluso en medio o por selección)
    if (diff < 0) {
      const borrados = Math.abs(diff);
      const nuevoValorReal =
        valor.slice(0, cursorPos) + valor.slice(cursorPos + borrados);

      setIndiceVisible(null);
      dispararOnChange(nuevoValorReal);

      requestAnimationFrame(() => {
        inputRef.current?.setSelectionRange(cursorPos, cursorPos);
      });
      return;
    }

    // 2. Se escribió o pegó uno o más caracteres (en cualquier posición)
    if (diff > 0) {
      const inicioInsercion = cursorPos - diff;
      const textoAgregado = entrada.slice(inicioInsercion, cursorPos);
      const nuevoValorReal =
        valor.slice(0, inicioInsercion) +
        textoAgregado +
        valor.slice(inicioInsercion);

      // Si escribió 1 carácter, lo mostramos temporalmente en su posición exacta;
      // si pegó varios caracteres de golpe, los ocultamos de inmediato.
      const nuevoIndiceVisible = diff === 1 ? inicioInsercion : null;
      setIndiceVisible(nuevoIndiceVisible);
      dispararOnChange(nuevoValorReal);

      requestAnimationFrame(() => {
        inputRef.current?.setSelectionRange(cursorPos, cursorPos);
      });

      if (nuevoIndiceVisible !== null) {
        timeoutRef.current = setTimeout(() => {
          setIndiceVisible(null);
        }, 400);
      }
      return;
    }

    // 3. Se reemplazó una selección por la misma cantidad de caracteres (diff === 0)
    if (diff === 0 && entrada !== textoVisible) {
      let inicio = 0;
      while (inicio < entrada.length && entrada[inicio] === textoVisible[inicio]) {
        inicio++;
      }
      let fin = entrada.length - 1;
      while (fin >= inicio && entrada[fin] === textoVisible[fin]) {
        fin--;
      }
      const textoReemplazado = entrada.slice(inicio, fin + 1);
      const nuevoValorReal =
        valor.slice(0, inicio) + textoReemplazado + valor.slice(fin + 1);

      setIndiceVisible(textoReemplazado.length === 1 ? inicio : null);
      dispararOnChange(nuevoValorReal);

      requestAnimationFrame(() => {
        inputRef.current?.setSelectionRange(cursorPos, cursorPos);
      });

      if (textoReemplazado.length === 1) {
        timeoutRef.current = setTimeout(() => {
          setIndiceVisible(null);
        }, 400);
      }
    }
  };

  return (
    <div>
      {etiqueta && (
        <label htmlFor={id} className="block text-xs font-medium text-slate-500 mb-1">
          {etiqueta}
        </label>
      )}
      <input
        ref={inputRef}
        id={id}
        type="text"
        required={required}
        autoComplete="off"
        spellCheck="false"
        value={textoVisible}
        onChange={handleChange}
        placeholder={placeholder}
        className={`w-full bg-slate-50 border rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none transition ${
          error ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300 focus:border-blue-500 focus:bg-white'
        } ${className}`}
      />
      {error && <span className="text-xs text-rose-600 mt-1 block font-medium">{error}</span>}
    </div>
  );
}
