'use client';

import { useState } from 'react';
import {
  aErrorCampo,
  crearCategoria,
  type Categoria,
  type TipoMovimiento,
} from '../services/movimientosService';
import { Botones, Campo, ErrorGeneral, Modal, claseControl } from './formulario';

interface Props {
  tipoInicial?: TipoMovimiento;
  /** true si se abre desde otro modal (el formulario de movimiento). */
  encima?: boolean;
  onCerrar: () => void;
  onCreada: (categoria: Categoria) => void;
}

const CAMPOS = ['nombre', 'tipo'];

export default function FormularioCategoria({ tipoInicial = 'gasto', encima, onCerrar, onCreada }: Props) {
  const [nombre, setNombre] = useState('');
  const [tipo, setTipo] = useState<TipoMovimiento>(tipoInicial);
  const [errores, setErrores] = useState<Record<string, string>>({});
  const [enviando, setEnviando] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrores({});
    setEnviando(true);
    try {
      const categoria = await crearCategoria({ nombre: nombre.trim(), tipo });
      onCreada(categoria);
    } catch (err) {
      const { campo, mensaje } = aErrorCampo(err);
      setErrores({ [CAMPOS.includes(campo) ? campo : 'general']: mensaje });
    } finally {
      setEnviando(false);
    }
  };

  return (
    <Modal titulo="Nueva categoría" encima={encima}>
      <ErrorGeneral mensaje={errores.general} />

      <form onSubmit={handleSubmit} className="space-y-4">
        <Campo etiqueta="Tipo" error={errores.tipo}>
          <div className="grid grid-cols-2 gap-2">
            {(['ingreso', 'gasto'] as const).map((opcion) => (
              <button
                key={opcion}
                type="button"
                onClick={() => setTipo(opcion)}
                aria-pressed={tipo === opcion}
                className={`py-2 rounded-xl text-sm font-medium border transition cursor-pointer ${
                  tipo === opcion
                    ? opcion === 'ingreso'
                      ? 'bg-emerald-50 border-emerald-500 text-emerald-700'
                      : 'bg-rose-50 border-rose-500 text-rose-700'
                    : 'bg-slate-50 border-slate-300 text-slate-600 hover:bg-slate-100'
                }`}
              >
                {opcion === 'ingreso' ? 'Ingreso' : 'Gasto'}
              </button>
            ))}
          </div>
        </Campo>

        <Campo etiqueta="Nombre" error={errores.nombre} htmlFor="categoria-nombre">
          <input
            id="categoria-nombre"
            type="text"
            autoFocus
            value={nombre}
            onChange={(e) => setNombre(e.target.value)}
            placeholder={tipo === 'ingreso' ? 'Ej. Ventas, Regalos' : 'Ej. Salud, Mascotas'}
            className={claseControl(errores.nombre)}
          />
        </Campo>

        <Botones onCancelar={onCerrar} textoConfirmar="Crear categoría" enviando={enviando} />
      </form>
    </Modal>
  );
}
