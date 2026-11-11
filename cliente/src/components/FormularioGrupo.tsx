'use client';

import { useState, useEffect } from 'react';
import { crearGrupo, GrupoResumen } from '../services/socialService';
import { listarMonedas, MonedaCatalogo } from '../services/cambioService';

interface FormularioGrupoProps {
  onCerrar: () => void;
  onCreado: (nuevoGrupo: GrupoResumen) => void;
}

export default function FormularioGrupo({ onCerrar, onCreado }: FormularioGrupoProps) {
  const [nombre, setNombre] = useState('');
  const [descripcion, setDescripcion] = useState('');
  const [moneda, setMoneda] = useState('USD');
  const [actividadFecha, setActividadFecha] = useState('');
  
  // Estado para las monedas disponibles (fábrica y propias)
  const [monedasDisponibles, setMonedasDisponibles] = useState<MonedaCatalogo[]>([]);
  const [cargandoMonedas, setCargandoMonedas] = useState(true);

  const [guardando, setGuardando] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Cargar las monedas existentes al montar el componente
  useEffect(() => {
    listarMonedas()
      .then((lista) => {
        setMonedasDisponibles(lista);
        if (lista.length > 0 && !lista.some((m) => m.codigo === moneda)) {
          setMoneda(lista[0].codigo);
        }
      })
      .catch(() => {
        // por si acaso si falla la carga
        setMonedasDisponibles([
          { codigo: 'USD', nombre: 'Dólar estadounidense', simbolo: '$', decimales: 2, de_fabrica: true },
          { codigo: 'VES', nombre: 'Bolívar', simbolo: 'Bs.', decimales: 2, de_fabrica: true }
        ]);
      })
      .finally(() => setCargandoMonedas(false));
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!nombre.trim() || !moneda.trim() || !actividadFecha.trim()) {
      setError('Por favor completa los campos obligatorios (Nombre, Moneda y Fecha/Actividad).');
      return;
    }

    setGuardando(true);
    setError(null);
    try {
      const nuevo = await crearGrupo({
        nombre: nombre.trim(),
        descripcion: descripcion.trim() || undefined,
        moneda: moneda.trim().toUpperCase(),
        actividad_fecha: actividadFecha.trim()
      });
      onCreado(nuevo);
    } catch (err: any) {
      setError(err?.mensaje || 'Error al crear el grupo.');
    } finally {
      setGuardando(false);
    }
  };

  return (
    <div className="fixed inset-0 bg-slate-900/40 backdrop-blur-xs flex items-center justify-center p-4 z-50">
      <div className="bg-white border border-slate-200 rounded-2xl p-6 max-w-md w-full shadow-xl relative">
        <button 
          onClick={onCerrar} 
          className="absolute top-4 right-4 text-slate-400 hover:text-slate-700 text-xl font-bold cursor-pointer"
        >
          ✕
        </button>
        
        <h2 className="text-xl font-bold mb-4 text-slate-900">Crear Nuevo Grupo</h2>

        {error && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-3 rounded-xl text-sm mb-4">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Nombre *</label>
            <input
              type="text"
              required
              value={nombre}
              onChange={(e) => setNombre(e.target.value)}
              placeholder="Ej: Viaje a Mérida"
              className="w-full bg-slate-50 border border-slate-300 rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none focus:border-blue-500"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-500 mb-1">Moneda *</label>
              <select
                value={moneda}
                onChange={(e) => setMoneda(e.target.value)}
                disabled={cargandoMonedas}
                className="w-full bg-slate-50 border border-slate-300 rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none focus:border-blue-500 disabled:opacity-50"
              >
                {monedasDisponibles.map((m) => (
                  <option key={m.codigo} value={m.codigo}>
                    {m.codigo} - {m.nombre}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-500 mb-1">Fecha / Actividad *</label>
              <input
                type="text"
                required
                value={actividadFecha}
                onChange={(e) => setActividadFecha(e.target.value)}
                placeholder="Ej: Marzo 2026"
                className="w-full bg-slate-50 border border-slate-300 rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none focus:border-blue-500"
              />
            </div>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Descripción (Opcional)</label>
            <input
              type="text"
              value={descripcion}
              onChange={(e) => setDescripcion(e.target.value)}
              placeholder="Ej: Gastos compartidos del viaje"
              className="w-full bg-slate-50 border border-slate-300 rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none focus:border-blue-500"
            />
          </div>

          <div className="flex justify-end space-x-3 pt-4 border-t border-slate-100">
            <button
              type="button"
              onClick={onCerrar}
              className="px-4 py-2 bg-slate-100 hover:bg-slate-200 text-slate-700 rounded-xl text-sm font-medium transition cursor-pointer"
            >
              Cancelar
            </button>
            <button
              type="submit"
              disabled={guardando || cargandoMonedas}
              className="px-5 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-medium transition shadow-sm cursor-pointer disabled:opacity-50"
            >
              {guardando ? 'Guardando...' : 'Crear Grupo'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
