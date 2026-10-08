# Grupo5-VibeCodersCur2

## Servidor

Esta sección describe cómo instalar y ejecutar el servidor Rust del proyecto.

### Requisitos

- Git.
- Rust 1.85 o posterior y Cargo.

Verifica que estén disponibles en una terminal:

```bash
git --version
rustc --version
cargo --version
```

Si un comando no se reconoce, instala la herramienta correspondiente desde su página oficial:

- **Git:** descarga el instalador para tu sistema operativo desde [git-scm.com/downloads](https://git-scm.com/downloads) y sigue las instrucciones.
- **Rust y Cargo:** instálalos desde [rustup.rs](https://rustup.rs/). Cargo se instala junto con Rust. La versión de `rustc` debe ser 1.85 o posterior; si es anterior, actualiza Rust con `rustup update`.

Después de instalar, abre una terminal nueva y vuelve a ejecutar los comandos de verificación.

### Descargar el proyecto

Clona el repositorio desde GitHub.

```bash
git clone https://github.com/CI3715/Grupo5-VibeCodersCur2.git
cd Grupo5-VibeCodersCur2/servidor
```

### Ejecutar el servidor

Desde la carpeta `servidor`, ejecuta:

```bash
cargo run
```

La primera ejecución descarga las dependencias declaradas en `Cargo.toml` y compila el servidor. Cuando aparezca el mensaje `Servidor ejecutándose en http://127.0.0.1:8000`, el servidor está listo. Mantén esa terminal abierta.

### Prueba de endpoints

En un navegador o en otra terminal, visita estas direcciones:

- `http://127.0.0.1:8000/` muestra `API de Cuentas Claras`.
- `http://127.0.0.1:8000/ping` devuelve un JSON indicando que el servidor está activo.

También puedes probarlos desde otra terminal con `curl`:

```bash
curl http://127.0.0.1:8000/
curl http://127.0.0.1:8000/ping
```

### Comandos útiles

Desde la carpeta `servidor`:

Por defecto, el servidor escucha en `127.0.0.1:8000`. Para cambiar la dirección en Linux o macOS:

```bash
SERVER_ADDR=127.0.0.1:8080 cargo run
```

En PowerShell de Windows:

```powershell
$env:SERVER_ADDR = "127.0.0.1:8080"
cargo run
```
