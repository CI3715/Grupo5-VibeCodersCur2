# Cómo sincronizar el libro con Git o con una carpeta compartida

> Esta guía describe el contrato acordado para la Entrega 8 (comandos Tauri,
> formato de exportación y los cinco tipos de error). Documenta la interfaz,
> no una pantalla ya construida: Daniela define las firmas finales del
> transporte, Angel conecta los comandos y el almacén de secretos, y Renata
> construye las pantallas de Exportar/Importar/Sincronización. Si algo
> cambia durante la integración, esta guía debe actualizarse para que siga
> describiendo lo que la app hace de verdad.

## Qué es "el libro" aquí

Tu libro personal (cuentas, movimientos, tasas, ajustes) es un conjunto de
eventos inmutables guardado en SQLite, local a cada dispositivo. Esta
sincronización **no toca el servidor**: es exclusivamente para que el mismo
usuario tenga su libro consistente entre, por ejemplo, su computadora y la
de su casa. Los gastos de grupo (servidor, Entrega 7) son un mecanismo
aparte y no se mezclan con esto.

## Dos formas de sincronizar

- **Carpeta compartida**: una carpeta sincronizada por vos (Syncthing,
  Dropbox, una USB, lo que sea). Cada dispositivo escribe sus propios
  archivos ahí; nunca edita los de otro.
- **Git**: un repositorio remoto (por ejemplo en GitHub, privado) que cada
  dispositivo clona, trae (`fetch`) y publica (`push`) con reintento si
  alguien más publicó primero.

En ambos casos, lo que viaja son **lotes de eventos cifrados**, nunca tu
token de sesión, el cursor del servidor, la cuenta elegida por grupo, la
cola de gastos pendientes ni tus credenciales.

## Primeros pasos

1. **Exportar una copia de seguridad** (recomendado antes de configurar
   nada): elige cifrar con una frase de al menos 12 caracteres — si la
   olvidas, esa copia no se puede recuperar — o exportar sin cifrar (solo
   para pruebas locales, nunca para compartir).

   ```
   exportar_libro({ ruta, cifrar: true, frase: "tu-frase-larga-y-privada" })
   → { eventos: 44 }
   ```

2. **Configurar el destino**: Git o carpeta, con sus credenciales si aplica,
   y la misma frase que vas a usar para cifrar lo que se publique.

   ```
   configurar_sincronizacion({ tipo: "git", destino: "git@...:repo.git",
                                credenciales: {...}, frase: "..." })
   ```

3. **Sincronizar**: trae lo nuevo de otros dispositivos, lo fusiona con tu
   libro local, y publica lo que tengas pendiente de enviar.

   ```
   sincronizar_libro() → { enviados, recibidos, rechazados: [...],
                            ultima_sincronizacion }
   ```

   Si la app está configurada, esto se dispara solo al abrirla y también
   con el botón "Sincronizar ahora".

4. **Ver el estado** en cualquier momento:

   ```
   estado_sincronizacion_libro() → { configurada, tipo, destino,
                                      ultima_sincronizacion }
   ```

## Importar en una instalación nueva

Si instalas la app en un dispositivo nuevo y quieres recuperar tu libro
desde una copia exportada:

```
importar_libro({ ruta, frase: "..." })
→ { nuevos, existentes, rechazados: [{ id, motivo }] }
```

- La primera vez, prácticamente todo cuenta como "nuevos".
- Si vuelves a importar el mismo archivo, debe decir "0 nuevos, N ya
  existían" — importar dos veces nunca duplica nada.
- Si algo sale mal, la frase incorrecta o un archivo dañado no cambian tu
  libro para nada: se valida todo el archivo antes de aplicar cualquier
  cosa.

## Qué hacer si algo falla

Los errores llegan siempre con uno de estos cinco tipos:

| tipo | qué significa |
|---|---|
| `frase_incorrecta` | la frase no abre ese archivo, o el archivo está dañado |
| `version_no_soportada` | el archivo es de un formato más nuevo que esta versión de la app |
| `archivo_invalido` | no es un archivo de Cuentas Claras, o está corrupto |
| `destino_inaccesible` | no se pudo conectar al remoto Git o a la carpeta |
| `credenciales_rechazadas` | el remoto Git rechazó las credenciales guardadas |

Ninguno de estos borra ni modifica tu libro local: en el peor caso, la
sincronización simplemente no avanzó esta vez.

## Qué no esperar

- No hay fusión "inteligente" de conflictos de montos: cada evento es
  inmutable, así que "fusionar" es solo unir conjuntos de eventos por id.
  Un ajuste corrige, nunca reemplaza.
- No importa en qué orden sincronicen dos dispositivos: el resultado final
  (mismos eventos, mismos saldos) es el mismo sin importar quién sincronizó
  primero.
