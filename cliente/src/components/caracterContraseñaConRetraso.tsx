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
  const [textoVisible, setTextoVisible] = useState(valor ? '•'.repeat(valor.length) : '');
  const timeoutRef = useRef<NodeJS.Timeout | null>(null);

  useEffect(() => {
    if (valor === '') {
      setTextoVisible('');
    }
  }, [valor]);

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
    const longitudAnterior = valor.length;
    const longitudNueva = entrada.length;

    if (timeoutRef.current) clearTimeout(timeoutRef.current);

    // 1. Si borró caracteres (al final o selección)
    if (longitudNueva < longitudAnterior) {
      const nuevoValorReal = valor.slice(0, longitudNueva);
      setTextoVisible('•'.repeat(nuevoValorReal.length));
      dispararOnChange(nuevoValorReal);
      return;
    }

    // 2. Si escribió o pegó uno o más caracteres nuevos
    if (longitudNueva > longitudAnterior) {
      const cantidadAgregada = longitudNueva - longitudAnterior;
      const textoAgregado = entrada.slice(-cantidadAgregada);
      const nuevoValorReal = valor + textoAgregado;

      // Todo en puntos excepto el último carácter recién escrito
      const puntosPrevios = '•'.repeat(Math.max(0, nuevoValorReal.length - 1));
      const ultimoCaracter = nuevoValorReal.slice(-1);
      setTextoVisible(puntosPrevios + ultimoCaracter);
      dispararOnChange(nuevoValorReal);

      // Ocultar el último carácter tras 400ms
      timeoutRef.current = setTimeout(() => {
        setTextoVisible('•'.repeat(nuevoValorReal.length));
      }, 400);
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
