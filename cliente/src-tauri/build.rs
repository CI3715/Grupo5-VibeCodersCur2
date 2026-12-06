fn main() {
    // La URL del servidor se fija al compilar (ver src/servidor_url.rs):
    // si cambia la variable hay que recompilar.
    println!("cargo:rerun-if-env-changed=CUENTAS_CLARAS_SERVIDOR");
    tauri_build::build()
}
