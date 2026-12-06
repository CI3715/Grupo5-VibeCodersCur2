'use client';

import { useEffect, useState } from 'react';
import {
  aErrorSocial,
  previsualizarDivision,
  registrarGastoGrupo,
  type Parte,
  type ReglaDivision,
  type TipoRegla,
} from '../services/gastosGrupoService';
import { fechaDeHoy, formatearMonto } from '../utils/montos';
import { Botones, Campo, ErrorGeneral, Modal, claseControl } from './formulario';

interface Props {
  grupoId: string;
  /** Nombres de usuario de los miembros que ya aceptaron. */
  miembros: string[];
  /** Pagador por defecto (normalmente, quien tiene la sesión). */
  usuarioActual?: string;
  onCerrar: () => void;
  /** Recibe el gasto tal como lo guardó el servidor. */
  onRegistrado: (gasto: unknown) => void;
}

const CAMPOS = ['concepto', 'monto', 'fecha', 'pagador', 'regla'];

const TIPOS: { valor: TipoRegla; texto: string }[] = [
  { valor: 'iguales', texto: 'Partes iguales' },
  { valor: 'porcentajes', texto: 'Porcentajes' },
  { valor: 'montos', texto: 'Montos fijos' },
];

/** Estado de la vista previa: las partes calculadas o por qué no cuadra. */
type Previa = { partes: Parte[] } | { mensaje: string; campo: string } | null;

export default function FormularioGastoGrupo({ grupoId, miembros, usuarioActual, onCerrar, onRegistrado }: Props) {
  const [concepto, setConcepto] = useState('');
  const [monto, setMonto] = useState('');
  const [fecha, setFecha] = useState(fechaDeHoy);
  const [pagador, setPagador] = useState(usuarioActual && miembros.includes(usuarioActual) ? usuarioActual : (miembros[0] ?? ''));
  const [tipo, setTipo] = useState<TipoRegla>('iguales');
  const [participantes, setParticipantes] = useState<string[]>(miembros);
  const [valores, setValores] = useState<Record<string, string>>({});
  const [previa, setPrevia] = useState<Previa>(null);
  const [errores, setErrores] = useState<Record<string, string>>({});
  const [enviando, setEnviando] = useState(false);

  const regla: ReglaDivision = {
    tipo,
    participantes: participantes.map((usuario) =>
      tipo === 'iguales' ? { usuario } : { usuario, valor: (valores[usuario] ?? '').trim() },
    ),
  };
  const claveRegla = JSON.stringify(regla);

  // Vista previa en vivo: se recalcula con el mismo crate que usa el servidor
  // un instante después de cada cambio.
  useEffect(() => {
    let vigente = true;
    const espera = setTimeout(() => {
      if (!monto.trim()) {
        setPrevia(null);
        return;
      }
      previsualizarDivision(monto.trim(), JSON.parse(claveRegla))
        .then((partes) => vigente && setPrevia({ partes }))
        .catch((err) => vigente && setPrevia(aErrorSocial(err)));
    }, 250);
    return () => {
      vigente = false;
      clearTimeout(espera);
    };
  }, [monto, claveRegla]);

  const alternarParticipante = (usuario: string) => {
    setParticipantes((actuales) =>
      actuales.includes(usuario) ? actuales.filter((u) => u !== usuario) : [...actuales, usuario],
    );
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrores({});
    setEnviando(true);
    try {
      const gasto = await registrarGastoGrupo({
        grupo_id: grupoId,
        concepto: concepto.trim(),
        monto: monto.trim(),
        fecha,
        pagador,
        regla,
      });
      onRegistrado(gasto);
    } catch (err) {
      const { campo, mensaje } = aErrorSocial(err);
      setErrores({ [CAMPOS.includes(campo) ? campo : 'general']: mensaje });
    } finally {
      setEnviando(false);
    }
  };

  const sufijo = tipo === 'porcentajes' ? '%' : tipo === 'montos' ? 'monto' : '';

  return (
    <Modal titulo="Nuevo gasto">
      <ErrorGeneral mensaje={errores.general} />

      <form onSubmit={handleSubmit} className="space-y-4">
        <Campo etiqueta="Concepto" error={errores.concepto} htmlFor="gasto-concepto">
          <input
            id="gasto-concepto"
            type="text"
            autoFocus
            value={concepto}
            onChange={(e) => setConcepto(e.target.value)}
            placeholder="Ej. Cena del viernes"
            className={claseControl(errores.concepto)}
          />
        </Campo>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <Campo etiqueta="Monto" error={errores.monto} htmlFor="gasto-monto">
            <input
              id="gasto-monto"
              type="text"
              inputMode="decimal"
              value={monto}
              onChange={(e) => setMonto(e.target.value)}
              placeholder="100.00"
              className={claseControl(errores.monto)}
            />
          </Campo>
          <Campo etiqueta="Fecha" error={errores.fecha} htmlFor="gasto-fecha">
            <input
              id="gasto-fecha"
              type="date"
              value={fecha}
              max={fechaDeHoy()}
              onChange={(e) => setFecha(e.target.value)}
              className={claseControl(errores.fecha)}
            />
          </Campo>
        </div>

        <Campo etiqueta="Pagó" error={errores.pagador} htmlFor="gasto-pagador">
          <select
            id="gasto-pagador"
            value={pagador}
            onChange={(e) => setPagador(e.target.value)}
            className={claseControl(errores.pagador)}
          >
            {miembros.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </Campo>

        <Campo etiqueta="Cómo se divide" error={errores.regla}>
          <div className="grid grid-cols-3 gap-2">
            {TIPOS.map((opcion) => (
              <button
                key={opcion.valor}
                type="button"
                onClick={() => setTipo(opcion.valor)}
                aria-pressed={tipo === opcion.valor}
                className={`py-2 rounded-xl text-xs font-medium border transition cursor-pointer ${
                  tipo === opcion.valor
                    ? 'bg-blue-50 border-blue-500 text-blue-700'
                    : 'bg-slate-50 border-slate-300 text-slate-600 hover:bg-slate-100'
                }`}
              >
                {opcion.texto}
              </button>
            ))}
          </div>
        </Campo>

        <fieldset className="space-y-2">
          <legend className="block text-xs font-medium text-slate-500 mb-1">Participantes</legend>
          {miembros.map((usuario) => {
            const incluido = participantes.includes(usuario);
            return (
              <div key={usuario} className="flex items-center gap-3">
                <label className="flex items-center gap-2 flex-1 text-sm text-slate-800 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={incluido}
                    onChange={() => alternarParticipante(usuario)}
                    className="h-4 w-4 accent-blue-600"
                  />
                  {usuario}
                </label>
                {tipo !== 'iguales' && incluido && (
                  <input
                    type="text"
                    inputMode="decimal"
                    aria-label={`${sufijo === '%' ? 'Porcentaje' : 'Monto'} de ${usuario}`}
                    value={valores[usuario] ?? ''}
                    onChange={(e) => setValores((v) => ({ ...v, [usuario]: e.target.value }))}
                    placeholder={sufijo === '%' ? '50' : '0.00'}
                    className="w-28 bg-slate-50 border border-slate-300 rounded-xl p-2 text-sm text-right focus:outline-none focus:border-blue-500"
                  />
                )}
                {tipo === 'porcentajes' && incluido && <span className="text-sm text-slate-500 w-3">%</span>}
              </div>
            );
          })}
        </fieldset>

        <VistaPrevia previa={previa} />

        <Botones onCancelar={onCerrar} textoConfirmar="Registrar gasto" enviando={enviando} />
      </form>
    </Modal>
  );
}

/** Cuánto le toca a cada uno, cuál parte lleva el redondeo, o la diferencia
 *  exacta cuando los porcentajes o montos no cuadran. */
function VistaPrevia({ previa }: { previa: Previa }) {
  if (!previa) {
    return <p className="text-xs text-slate-500">Escribe el monto para ver cuánto le toca a cada uno.</p>;
  }
  if ('mensaje' in previa) {
    return (
      <div role="status" className="bg-amber-50 border border-amber-300 text-amber-800 p-3 rounded-xl text-sm">
        {previa.mensaje}
      </div>
    );
  }
  return (
    <div role="status" className="bg-slate-50 border border-slate-200 rounded-xl p-3">
      <p className="text-xs font-medium text-slate-500 mb-2">Vista previa</p>
      <ul className="space-y-1 text-sm">
        {previa.partes.map((parte) => (
          <li key={parte.usuario} className="flex justify-between items-center gap-2">
            <span className="text-slate-800">{parte.usuario}</span>
            <span className="flex items-center gap-2">
              {parte.con_residuo && (
                <span className="text-[11px] font-medium px-2 py-0.5 rounded-full bg-blue-50 text-blue-700">
                  incluye 0,01 de redondeo
                </span>
              )}
              <span className="font-semibold text-slate-900 tabular-nums">{formatearMonto(parte.monto, 2)}</span>
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
