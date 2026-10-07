import type { NextConfig } from "next";

// Tauri no ejecuta un servidor de Node: carga los archivos estáticos que
// genera `next build` en la carpeta `out/` (ver src-tauri/tauri.conf.json).
const nextConfig: NextConfig = {
  output: "export",
  images: {
    // La optimización de imágenes de Next requiere servidor; en export se desactiva.
    unoptimized: true,
  },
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
