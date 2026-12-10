# ADR 0013: La app también se distribuye en Android (`.apk` ARM64)

- **Estado:** aceptada. Reemplaza la línea del ADR 0008 que dejaba Android fuera de la Entrega 10.
- **Fecha:** 2026-12-10

## Contexto

El ADR 0008 eligió Tauri 2 en parte porque también compila para Android, pero dejó el `.apk` fuera de la Entrega 10. Al final de la entrega el equipo decidió publicarlo. La app es la misma: el núcleo en Rust, la interfaz exportada de Next.js y SQLite. Cambian el empaquetado, el almacén de secretos y la red.

## Decisión

- **Un `.apk` en cada Release.** Lo genera el job `android` de `.github/workflows/release.yml`, junto al `.msi` y al `.deb`, desde el mismo commit. Su SHA-256 va en `SHA256SUMS.txt`.
- **Solo ARM64** (`aarch64-linux-android`).
- **Firma:** con el tag se firma con el certificado del equipo, que vive en los secretos del repositorio (`ANDROID_KEY_BASE64`, `ANDROID_KEY_PASSWORD`, `ANDROID_KEY_ALIAS`). En los PR se firma con una clave temporal, solo para comprobar que compila y que la firma es válida. Para actualizar la app hay que instalar un `.apk` firmado con el mismo certificado.
- **Secretos:** en Android `keyring` no tiene un almacén del sistema. La app usa `android-native-keyring-store`, que guarda en el Keystore de Android detrás de la misma interfaz. El resto del código no cambia.
- **Red:** `reqwest` usa rustls con los certificados raíz incluidos en la app (`rustls-tls`), así HTTPS funciona igual en Android que en escritorio. La URL del servidor es la misma de compilación (`CUENTAS_CLARAS_SERVIDOR`).
- **Sin sincronización por Git en Android.** La sincronización por carpeta y la de gastos de grupo funcionan igual que en escritorio.

## Alternativas consideradas

1. **No publicar el `.apk`,** que era lo que decía el ADR 0008. Se descartó porque el núcleo ya compilaba para Android y el costo era sobre todo de CI.
2. **Compilar también `armv7` y `x86_64`:** cubre teléfonos de 32 bits y emuladores, pero alarga cada Release y no tenemos dónde probarlos.
3. **Habilitar Git en Android:** necesita `git2` con OpenSSL compilado para Android y las credenciales en el Keystore, y no se probó en un teléfono.

## Consecuencias

- Hay un tercer instalador que revisar en cada Release, y el job de Android es el más lento.
- Los dos límites (sin Git y solo ARM64) están en `docs/deuda-tecnica.md` con su plan y horas.
- Si se pierde el certificado de firma, los usuarios tienen que desinstalar la app para instalar la nueva y pierden su libro si no lo exportaron antes. El certificado no puede vivir solo en los secretos de GitHub.
- El núcleo no cambió: `dominio` y `aplicacion` no saben en qué plataforma corren (ADR 0009).
