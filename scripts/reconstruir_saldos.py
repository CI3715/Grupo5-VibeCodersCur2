#!/usr/bin/env python3
"""Reconstruye el saldo de cada cuenta desde una exportacion sin cifrar (RNF-04).

Solo usa la biblioteca estandar y el formato publicado; no usa codigo de la app.
Uso: python3 scripts/reconstruir_saldos.py <exportacion>
"""

import argparse
import json
import sys
from decimal import Decimal, InvalidOperation

FORMATO = "cuentas-claras-libro"
VERSION = 1

# Eventos del libro que no cambian el saldo de ninguna cuenta
SIN_EFECTO_EN_SALDOS = {
    "CategoriaCreada",
    "MonedaCreada",
    "TasaRegistrada",
    "TasaEliminada",
    "MonedaBaseCambiada",
    "CategoriaRenombrada",
    "CategoriaArchivada",
    "CategoriaEliminada",
    "PresupuestoDefinido",
    "PresupuestoQuitado",
}


class ErrorFormato(Exception):
    pass


def reconstruir(texto):
    """Devuelve [(nombre, moneda, saldo)] ordenado por nombre."""
    lineas = texto.splitlines()
    if not lineas:
        raise ErrorFormato("El archivo está vacío.")

    encabezado = _leer_json(lineas[0], 1)
    if encabezado.get("formato") != FORMATO:
        raise ErrorFormato("El archivo no es una exportación sin cifrar de Cuentas Claras.")
    if encabezado.get("version") != VERSION:
        raise ErrorFormato(
            f"El archivo usa la versión {encabezado.get('version')} del formato "
            f"y esta herramienta lee la versión {VERSION}."
        )

    eventos = [
        (numero, _leer_json(linea, numero))
        for numero, linea in enumerate(lineas[1:], start=2)
        if linea.strip()
    ]
    if len(eventos) != encabezado.get("eventos"):
        raise ErrorFormato(
            f"El encabezado indica {encabezado.get('eventos')} eventos "
            f"y el archivo tiene {len(eventos)}: puede estar incompleto."
        )

    ids = set()
    for numero, evento in eventos:
        id_evento = _campo(evento, "id", numero)
        if id_evento in ids:
            raise ErrorFormato(f"Línea {numero}: el evento {id_evento} está repetido.")
        ids.add(id_evento)

    # Primero las cuentas: un evento puede aparecer antes que la cuenta que afecta
    cuentas = {}
    for numero, evento in eventos:
        if _campo(evento, "tipo", numero) == "CuentaCreada":
            datos = _campo(evento, "datos", numero)
            cuentas[_campo(datos, "cuenta_id", numero)] = {
                "nombre": _campo(datos, "nombre", numero),
                "moneda": _campo(datos, "moneda", numero),
                "saldo": _monto(_campo(datos, "saldo_inicial", numero), numero),
            }

    for numero, evento in eventos:
        tipo = evento["tipo"]
        if tipo == "CuentaCreada" or tipo in SIN_EFECTO_EN_SALDOS:
            continue
        datos = _campo(evento, "datos", numero)
        if tipo == "MovimientoRegistrado":
            monto = _monto(_campo(datos, "monto", numero), numero)
            tipo_movimiento = _campo(datos, "tipo", numero)
            if tipo_movimiento == "ingreso":
                efecto = monto
            elif tipo_movimiento == "gasto":
                efecto = -monto
            else:
                raise ErrorFormato(
                    f"Línea {numero}: tipo de movimiento desconocido «{tipo_movimiento}»."
                )
        elif tipo == "MovimientoCorregido":
            efecto = _monto(_campo(datos, "diferencia", numero), numero)
        elif tipo == "GastoDeGrupoAplicado":
            efecto = -_monto(_campo(datos, "monto", numero), numero)
        else:
            raise ErrorFormato(f"Línea {numero}: tipo de evento desconocido «{tipo}».")

        cuenta_id = _campo(datos, "cuenta_id", numero)
        if cuenta_id not in cuentas:
            raise ErrorFormato(f"Línea {numero}: la cuenta {cuenta_id} no existe en el archivo.")
        cuentas[cuenta_id]["saldo"] += efecto

    return sorted(
        (cuenta["nombre"], cuenta["moneda"], format(cuenta["saldo"], "f"))
        for cuenta in cuentas.values()
    )


def _leer_json(linea, numero):
    try:
        valor = json.loads(linea)
    except json.JSONDecodeError:
        raise ErrorFormato(f"Línea {numero}: no es JSON válido.") from None
    if not isinstance(valor, dict):
        raise ErrorFormato(f"Línea {numero}: se esperaba un objeto JSON.")
    return valor


def _campo(objeto, nombre, numero):
    if not isinstance(objeto, dict) or nombre not in objeto:
        raise ErrorFormato(f"Línea {numero}: falta el campo «{nombre}».")
    return objeto[nombre]


def _monto(texto, numero):
    # Los montos van como texto: un numero JSON pasaria por coma flotante
    try:
        valor = Decimal(texto) if isinstance(texto, str) else None
    except InvalidOperation:
        valor = None
    if valor is None or not valor.is_finite():
        raise ErrorFormato(f"Línea {numero}: el monto «{texto}» no es válido.")
    return valor


def main(argumentos=None):
    parser = argparse.ArgumentParser(
        description="Reconstruye los saldos desde una exportación sin cifrar de Cuentas Claras."
    )
    parser.add_argument("archivo", help="exportación sin cifrar")
    ruta = parser.parse_args(argumentos).archivo

    try:
        with open(ruta, encoding="utf-8") as archivo:
            saldos = reconstruir(archivo.read())
    except (OSError, UnicodeDecodeError, ErrorFormato) as error:
        print(f"Error: {error}", file=sys.stderr)
        return 1

    for nombre, moneda, saldo in saldos:
        print(f"{nombre} ({moneda}): {saldo}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
