# Prueba de RNF-04: saldos desde una exportacion sin cifrar, sin la app
# Correr: python3 -m unittest discover -s scripts

import ast
import random
import subprocess
import sys
import unittest
from pathlib import Path

from reconstruir_saldos import ErrorFormato, reconstruir

CARPETA = Path(__file__).parent
SCRIPT = CARPETA / "reconstruir_saldos.py"
EJEMPLO = CARPETA / "ejemplos" / "exportacion_sin_cifrar.jsonl"

# Seccion 2.6: Efectivo pasa de 151.67 a 166.67 con los movimientos de laptop y telefono
SALDOS_DEL_EJEMPLO = [("Caja fuerte", "ORO", "10.750"), ("Efectivo", "USD", "166.67")]


def lineas_del_ejemplo():
    return EJEMPLO.read_text(encoding="utf-8").splitlines()


def con_lineas(encabezado, eventos):
    return "\n".join([encabezado, *eventos]) + "\n"


class ReconstruirSaldos(unittest.TestCase):
    def test_reconstruye_los_saldos_del_ejemplo(self):
        self.assertEqual(reconstruir(EJEMPLO.read_text(encoding="utf-8")), SALDOS_DEL_EJEMPLO)

    def test_el_orden_de_los_eventos_no_cambia_los_saldos(self):
        encabezado, *eventos = lineas_del_ejemplo()
        azar = random.Random(8)
        for _ in range(20):
            azar.shuffle(eventos)
            self.assertEqual(reconstruir(con_lineas(encabezado, eventos)), SALDOS_DEL_EJEMPLO)

    def test_los_eventos_de_la_entrega_9_no_cambian_los_saldos(self):
        encabezado, *eventos = lineas_del_ejemplo()
        datos = {
            "CategoriaCreada": '{"categoria_id":"sub-mercado","nombre":"Mercado","tipo":"gasto","padre_id":"cat-alimentacion"}',
            "CategoriaRenombrada": '{"categoria_id":"sub-mercado","nombre":"Supermercado"}',
            "CategoriaArchivada": '{"categoria_id":"sub-mercado"}',
            "CategoriaEliminada": '{"categoria_id":"sub-mercado"}',
            "PresupuestoDefinido": '{"categoria_id":"cat-alimentacion","limite":"60000.00","moneda":"VES","umbral":"0.8","desde_mes":"2026-11"}',
            "PresupuestoQuitado": '{"categoria_id":"cat-alimentacion","desde_mes":"2026-12"}',
        }
        for i, (tipo, d) in enumerate(datos.items()):
            eventos.append(
                f'{{"id":"e9-{i}","tipo":"{tipo}","registrado_en":"2026-11-30T10:0{i}:00+00:00","dispositivo":"laptop","datos":{d}}}'
            )
        encabezado = encabezado.replace('"eventos":17', f'"eventos":{len(eventos)}')
        self.assertEqual(reconstruir(con_lineas(encabezado, eventos)), SALDOS_DEL_EJEMPLO)

    def test_desde_la_linea_de_comandos(self):
        salida = subprocess.run(
            [sys.executable, "-I", str(SCRIPT), str(EJEMPLO)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=True,
        )
        self.assertEqual(salida.stdout, "Caja fuerte (ORO): 10.750\nEfectivo (USD): 166.67\n")

    def test_solo_usa_la_biblioteca_estandar(self):
        arbol = ast.parse(SCRIPT.read_text(encoding="utf-8"))
        modulos = {
            nombre.name.split(".")[0]
            for nodo in ast.walk(arbol)
            if isinstance(nodo, ast.Import)
            for nombre in nodo.names
        } | {
            nodo.module.split(".")[0]
            for nodo in ast.walk(arbol)
            if isinstance(nodo, ast.ImportFrom)
        }
        self.assertLessEqual(modulos, set(sys.stdlib_module_names))


class ArchivosQueNoSePuedenUsar(unittest.TestCase):
    def assert_rechaza(self, texto, mensaje):
        with self.assertRaises(ErrorFormato) as contexto:
            reconstruir(texto)
        self.assertIn(mensaje, str(contexto.exception))

    def test_un_archivo_incompleto(self):
        encabezado, *eventos = lineas_del_ejemplo()
        self.assert_rechaza(con_lineas(encabezado, eventos[:-1]), "puede estar incompleto")

    def test_un_evento_repetido(self):
        encabezado, *eventos = lineas_del_ejemplo()
        encabezado = encabezado.replace('"eventos":17', '"eventos":18')
        self.assert_rechaza(con_lineas(encabezado, [*eventos, eventos[-1]]), "está repetido")

    def test_un_tipo_de_evento_desconocido(self):
        encabezado, *eventos = lineas_del_ejemplo()
        eventos[-1] = eventos[-1].replace("MovimientoRegistrado", "MovimientoInventado")
        self.assert_rechaza(con_lineas(encabezado, eventos), "MovimientoInventado")

    def test_un_monto_numerico_en_vez_de_texto(self):
        encabezado, *eventos = lineas_del_ejemplo()
        eventos[-1] = eventos[-1].replace('"monto":"10.00"', '"monto":10.0')
        self.assert_rechaza(con_lineas(encabezado, eventos), "no es válido")

    def test_otra_version_o_un_archivo_cifrado(self):
        encabezado, *eventos = lineas_del_ejemplo()
        self.assert_rechaza(
            con_lineas(encabezado.replace('"version":1', '"version":2'), eventos), "versión 2"
        )
        cifrado = '{"formato":"cuentas-claras-cifrado","version":1}\nAAAA'
        self.assert_rechaza(cifrado, "no es una exportación")
        self.assert_rechaza("", "vacío")


if __name__ == "__main__":
    unittest.main()
