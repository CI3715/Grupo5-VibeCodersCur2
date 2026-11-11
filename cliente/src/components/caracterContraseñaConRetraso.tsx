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
}

export default function CaracterContraseñaConRetraso({
  id = 'contrasena',
  etiqueta = 'Contraseña',
  valor,
  onChange,
  error,
  placeholder = '••••••••••',
  className = '',
}: Props) {
  // Estado para lo que el usuario ve realmente en pantalla
  const [textoVisible, setTextoVisible] = useState(valor);
  const ultimoIndiceRef = useRef<number>(-1);
  const timeoutRef = useRef<NodeJS.Timeout | null>(null);

  // Sincronizar si el valor cambia externamente
  useEffect(() => {
    if (valor === '') {
      setTextoVisible('');
      ultimoIndiceRef.current = -1;
    }
  }, [valor]);

  const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const nuevoValorReal = e.target.value;
    const longitudAnterior = valor.length;
    const longitudNueva = nuevoValorReal.length;

    // Detectar si están borrando (backspace)
    if (longitudNueva < longitudAnterior) {
      setTextoVisible(nuevoValorReal);
      // Notificar al componente padre el cambio real
      dispararOnChange(nuevoValorReal);
      return;
    }

    // Detectar si están escribiendo un nuevo carácter
    if (longitudNueva > longitudAnterior) {
      const caracterNuevo = nuevoValorReal[longitudNueva - 1];
      
      // Armar la cadena visual: mostrar todo en puntos excepto el último carácter recién escrito
      let visualTemporal = '';
      for (let i = 0; i < longitudNueva - 1; i++) {
        // Si ya era un punto, mantenerlo; si había texto, convertirlo en punto
        visualTemporal += textoVisible[i] && textoVisible[i] !== '•' ? '•' : (textoVisible[i] || '•');
      }
      visualTemporal += caracterNuevo; // Agregamos el nuevo carácter visible al final

      setTextoVisible(visualTemporal);
      dispararOnChange(nuevoValorReal);

      // Limpiar temporizador anterior si existía
      if (timeoutRef.current) clearTimeout(timeoutRef.current);

      // Programar para que después de 400ms el último carácter también se vuelva un punto
      timeoutRef.current = setTimeout(() => {
        setTextoVisible((prev) => {
          if (!prev) return '';
          return prev.replace(/.$/, '•');
        });
      }, 400); // 400 milisegundos de visibilidad
    }
  };

  const dispararOnChange = (valorReal: string) => {
    // Simulamos el evento que espera React para actualizar el estado del formulario principal
    const event = {
      target: {
        name: id,
        value: valorReal,
      },
    } as unknown as React.ChangeEvent<HTMLInputElement>;
    onChange(event);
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
        type="text" // Usamos text para permitir mostrar temporalmente el caracter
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
