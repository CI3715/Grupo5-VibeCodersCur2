import type { NextConfig } from "next";

// Tauri no ejecuta un servidor de Node: carga los archivos estáticos que
// genera `next build` en la carpeta `out/` (ver src-tauri/tauri.conf.json).
// Por eso no se pueden usar funciones que requieren servidor (API Routes,
// Server Actions, cookies/headers); la comunicación con el backend va por
// comandos de Tauri con `invoke()`.
const nextConfig: NextConfig = {
  output: "export",
  images: {
    // La optimización de imágenes de Next requiere servidor; en export se desactiva.
    unoptimized: true,
  },
  // Procesa los .css con Tailwind v4 al compilar con Turbopack.
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
};

export default nextConfig;
