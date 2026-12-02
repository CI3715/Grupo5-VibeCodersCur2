'use client';

import { useState } from 'react';
import { Botones, Campo, ErrorGeneral, Modal, claseControl } from './formulario';
import {
  crearCategoria,
  type Categoria,
  type ErrorComando,
  type TipoCategoria,
} from '../services/categoriasService';

interface Props {
  tipoInicial?: TipoCategoria;
  /** Si se pasa, crea una subcategoría bajo esta categoría (hereda su tipo). */
  categoriaPadre?: Categoria | null;
  /** true si se abre encima de otro modal. */
  encima?: boolean;
  onCerrar: () => void;
  onCreada: () => void;
}

const CAMPOS = ['nombre', 'tipo', 'padre_id'];

export default function FormularioCategoria({
  tipoInicial = 'gasto',
  categoriaPadre = null,
  encima,
  onCerrar,
  onCreada,
}: Props) {
  const esSubcategoria = Boolean(categoriaPadre);
  const [nombre, setNombre] = useState('');
  const [tipo, setTipo] = useState<TipoCategoria>(categoriaPadre?.tipo ?? tipoInicial);
  const [errores, setErrores] = useState<Record<string, string>>({});
  const [enviando, setEnviando] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrores({});
    setEnviando(true);
    try {
      await crearCategoria({
        nombre: nombre.trim(),
        tipo: esSubcategoria ? undefined : tipo,
        padre_id: categoriaPadre ? categoriaPadre.id : null,
      });
      onCreada();
    } catch (err) {
      const e = err as ErrorComando;
      const campo = e?.campo && CAMPOS.includes(e.campo) ? e.campo : 'general';
      setErrores({ [campo]: e?.mensaje ?? 'No se pudo crear la categoría.' });
    } finally {
      setEnviando(false);
    }
  };

  return (
    <Modal
      titulo={esSubcategoria ? `Nueva subcategoría en "${categoriaPadre?.nombre}"` : 'Nueva categoría'}
      encima={encima}
    >
      <ErrorGeneral mensaje={errores.general} />

      <form onSubmit={handleSubmit} className="space-y-4">
        {esSubcategoria && categoriaPadre ? (
          <div className="rounded-xl bg-slate-50 border border-slate-200 px-3.5 py-2.5 text-sm text-slate-600">
            Tipo heredado de <strong>{categoriaPadre.nombre}</strong>:{' '}
            <span className="font-semibold capitalize">
              {categoriaPadre.tipo === 'ingreso' ? 'Ingreso' : 'Gasto'}
            </span>
          </div>
        ) : (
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
        )}

        <Campo etiqueta="Nombre" error={errores.nombre} htmlFor="categoria-nombre">
          <input
            id="categoria-nombre"
            type="text"
            autoFocus
            value={nombre}
            onChange={(e) => setNombre(e.target.value)}
            placeholder={
              esSubcategoria
                ? 'Ej. Mercado, Delivery, Gasolina'
                : tipo === 'ingreso'
                ? 'Ej. Ventas, Regalos'
                : 'Ej. Alimentación, Transporte'
            }
            className={claseControl(errores.nombre)}
          />
        </Campo>

        <Botones
          onCancelar={onCerrar}
          textoConfirmar={esSubcategoria ? 'Crear subcategoría' : 'Crear categoría'}
          enviando={enviando}
        />
      </form>
    </Modal>
  );
}
