'use client';

import { useEffect, useState } from 'react';
import {
  aErrorCampo,
  listarCategorias,
  previsualizarMovimiento,
  registrarMovimiento,
  sugerirCategoria,
  type Categoria,
  type MovimientoDto,
  type SugerenciaCategoria,
  type TipoMovimiento,
} from '../services/movimientosService';
import { opcionesCategoria } from '../services/categoriasService';
import { fechaDeHoy, formatearMonto } from '../utils/montos';
import FormularioCategoria from './FormularioCategoria';
import { AvisoSaldoNegativo, Botones, Campo, ErrorGeneral, Modal, claseControl } from './formulario';

interface Props {
  cuenta: { id: string; nombre: string; saldo: string };
  moneda: { codigo: string; simbolo: string; decimales: number };
  onCerrar: () => void;
  onRegistrado: (movimiento: MovimientoDto) => void;
}

const CAMPOS = ['tipo', 'categoria', 'monto', 'fecha', 'nota'];

export default function FormularioMovimiento({ cuenta, moneda, onCerrar, onRegistrado }: Props) {
  const [categorias, setCategorias] = useState<Categoria[]>([]);
  const [tipo, setTipo] = useState<TipoMovimiento>('gasto');
  const [categoriaId, setCategoriaId] = useState('');
  const [monto, setMonto] = useState('');
  const [fecha, setFecha] = useState(fechaDeHoy);
  const [nota, setNota] = useState('');
  const [errores, setErrores] = useState<Record<string, string>>({});
  const [enviando, setEnviando] = useState(false);
  const [creandoCategoria, setCreandoCategoria] = useState(false);

  // Sugerencia automática al escribir la nota (Entrega 9)
  const [sugerencia, setSugerencia] = useState<SugerenciaCategoria | null>(null);
  const [seleccionManual, setSeleccionManual] = useState(false);

  useEffect(() => {
    listarCategorias(false)
      .then(setCategorias)
      .catch(() => setErrores({ general: 'No se pudieron cargar las categorías.' }));
  }, []);

  const limpiarErrorCategoria = () =>
    setErrores((actuales) => {
      const resto = { ...actuales };
      delete resto.categoria;
      return resto;
    });

  // Consulta sugerir_categoria mientras se escribe la nota (solo para gastos y si no eligió manualmente)
  useEffect(() => {
    if (tipo !== 'gasto' || seleccionManual) return;

    const texto = nota.trim();
    const corto = texto.length < 3;

    const timer = setTimeout(async () => {
      if (corto) {
        setSugerencia(null);
        return;
      }
      try {
        const res = await sugerirCategoria(texto);
        if (res && categorias.some((c) => c.id === res.categoria_id && c.tipo === 'gasto')) {
          setSugerencia(res);
          setCategoriaId(res.categoria_id);
          limpiarErrorCategoria();
        } else {
          setSugerencia(null);
        }
      } catch {
        // Silencioso: si falla la sugerencia el usuario elige manualmente
      }
    }, corto ? 0 : 300);

    return () => clearTimeout(timer);
  }, [nota, tipo, seleccionManual, categorias]);

  const categoriasDelTipo = categorias.filter((c) => c.tipo === tipo);

  // Solo un gasto puede dejar el saldo en negativo. El núcleo calcula el
  // saldo resultante; con un monto aún inválido no hay aviso y el error sale
  // junto al campo al registrar.
  const [saldoResultante, setSaldoResultante] = useState<string | null>(null);
  useEffect(() => {
    const valor = monto.trim();
    let vigente = true;
    const pedir =
      tipo === 'gasto' && valor
        ? previsualizarMovimiento({ cuenta_id: cuenta.id, tipo, monto: valor })
            .then((vista) => (vista.queda_negativo ? vista.saldo_resultante : null))
            .catch(() => null)
        : Promise.resolve(null);
    pedir.then((resultado) => {
      if (vigente) setSaldoResultante(resultado);
    });
    return () => {
      vigente = false;
    };
  }, [cuenta.id, monto, tipo]);
  const quedaNegativo = saldoResultante !== null;

  const cambiarTipo = (nuevo: TipoMovimiento) => {
    setTipo(nuevo);
    setCategoriaId('');
    setSugerencia(null);
    setSeleccionManual(false);
    limpiarErrorCategoria();
  };

  const handleCambioCategoriaManual = (nuevoId: string) => {
    setCategoriaId(nuevoId);
    setSeleccionManual(nuevoId !== '');
    if (sugerencia && nuevoId !== sugerencia.categoria_id) {
      setSugerencia(null);
    }
    limpiarErrorCategoria();
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!categoriaId) {
      setErrores({ categoria: 'Elige una categoría.' });
      return;
    }
    setErrores({});
    setEnviando(true);
    try {
      const movimiento = await registrarMovimiento({
        cuenta_id: cuenta.id,
        tipo,
        categoria_id: categoriaId,
        monto: monto.trim(),
        fecha,
        nota: nota.trim() || undefined,
      });
      onRegistrado(movimiento);
    } catch (err) {
      const { campo, mensaje } = aErrorCampo(err);
      setErrores({ [CAMPOS.includes(campo) ? campo : 'general']: mensaje });
    } finally {
      setEnviando(false);
    }
  };

  return (
    <>
      <Modal titulo={`Nuevo movimiento · ${cuenta.nombre}`}>
        <ErrorGeneral mensaje={errores.general} />

        <form onSubmit={handleSubmit} className="space-y-4">
          <Campo etiqueta="Tipo" error={errores.tipo}>
            <div className="grid grid-cols-2 gap-2">
              {(['ingreso', 'gasto'] as const).map((opcion) => (
                <button
                  key={opcion}
                  type="button"
                  onClick={() => cambiarTipo(opcion)}
                  aria-pressed={tipo === opcion}
                  className={`py-2 rounded-xl text-sm font-medium border transition cursor-pointer ${
                    tipo === opcion
                      ? opcion === 'ingreso'
                        ? 'bg-emerald-50 border-emerald-500 text-emerald-700'
                        : 'bg-rose-50 border-rose-500 text-rose-700'
                      : 'bg-slate-50 border-slate-300 text-slate-600 hover:bg-slate-100'
                  }`}
                >
                  {opcion === 'ingreso' ? '+ Ingreso' : '− Gasto'}
                </button>
              ))}
            </div>
          </Campo>

          <Campo etiqueta="Nota (opcional)" error={errores.nota} htmlFor="movimiento-nota">
            <input
              id="movimiento-nota"
              type="text"
              value={nota}
              onChange={(e) => setNota(e.target.value)}
              placeholder="Ej. Mercado del sábado"
              className={claseControl(errores.nota)}
            />
          </Campo>

          <Campo etiqueta="Categoría" error={errores.categoria} htmlFor="movimiento-categoria">
            <div className="flex gap-2">
              <select
                id="movimiento-categoria"
                value={categoriaId}
                onChange={(e) => handleCambioCategoriaManual(e.target.value)}
                className={claseControl(errores.categoria)}
              >
                <option value="">Elige una categoría…</option>
                {opcionesCategoria(categoriasDelTipo).map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.etiqueta}
                  </option>
                ))}
              </select>
              <button
                type="button"
                onClick={() => setCreandoCategoria(true)}
                title="Crear una categoría nueva"
                className="shrink-0 px-3 bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 rounded-xl text-sm font-medium transition cursor-pointer"
              >
                + Nueva
              </button>
            </div>

            {sugerencia && categoriaId === sugerencia.categoria_id && (
              <p className="mt-1.5 text-xs text-blue-700 bg-blue-50 border border-blue-200 rounded-lg px-2.5 py-1.5 flex items-center justify-between gap-2">
                <span>
                  <strong className="font-semibold">Sugerida: {sugerencia.ruta}</strong> · {sugerencia.motivo}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    setSugerencia(null);
                    setCategoriaId('');
                    setSeleccionManual(true);
                  }}
                  className="text-[11px] underline text-blue-800 hover:text-blue-950 shrink-0 cursor-pointer"
                >
                  Quitar
                </button>
              </p>
            )}
          </Campo>

          <Campo etiqueta={`Monto (${moneda.simbolo})`} error={errores.monto} htmlFor="movimiento-monto">
            <input
              id="movimiento-monto"
              type="text"
              inputMode="decimal"
              value={monto}
              onChange={(e) => setMonto(e.target.value)}
              placeholder={moneda.decimales > 0 ? `0.${'0'.repeat(moneda.decimales)}` : '0'}
              className={claseControl(errores.monto)}
            />
          </Campo>

          <Campo etiqueta="Fecha" error={errores.fecha} htmlFor="movimiento-fecha">
            <input
              id="movimiento-fecha"
              type="date"
              value={fecha}
              max={fechaDeHoy()}
              onChange={(e) => setFecha(e.target.value)}
              className={claseControl(errores.fecha)}
            />
          </Campo>

          {quedaNegativo && (
            <AvisoSaldoNegativo>
              Con este gasto el saldo de <strong>{cuenta.nombre}</strong> quedará en{' '}
              <strong>
                {moneda.simbolo} {formatearMonto(saldoResultante!, moneda.decimales)}
              </strong>
              . Puedes registrarlo igual si es correcto.
            </AvisoSaldoNegativo>
          )}

          <Botones
            onCancelar={onCerrar}
            textoConfirmar={quedaNegativo ? 'Registrar de todos modos' : 'Registrar'}
            enviando={enviando}
            peligro={quedaNegativo}
          />
        </form>
      </Modal>

      {creandoCategoria && (
        <FormularioCategoria
          tipoInicial={tipo}
          encima
          onCerrar={() => setCreandoCategoria(false)}
          onCreada={async () => {
            setCreandoCategoria(false);
            try {
              const actualizadas = await listarCategorias(false);
              setCategorias(actualizadas);
              const delTipo = actualizadas.filter((c) => c.tipo === tipo);
              const ultima = delTipo[delTipo.length - 1];
              if (ultima) {
                setCategoriaId(ultima.id);
                setSeleccionManual(true);
                setSugerencia(null);
                limpiarErrorCategoria();
              }
            } catch {
              // Si falla la recarga, el usuario conserva la lista anterior
            }
          }}
        />
      )}
    </>
  );
}
