// Evita que se abra una consola adicional en Windows en modo release. NO ELIMINAR.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    cliente_cuentas_claras_lib::run();
}
