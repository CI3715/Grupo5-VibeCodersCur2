import type { Metadata, Viewport } from "next";
import "./globals.css";

// Sin next/font/google: esa fuente se descarga de internet y la app debe
// funcionar sin red (sección 2.4). Se usan las fuentes del sistema (globals.css).

export const metadata: Metadata = {
  title: "Cuentas Claras",
  description: "Cliente de escritorio de Cuentas Claras",
};

// En Android la app ocupa toda la pantalla, también debajo de la barra de
// estado. viewportFit "cover" activa env(safe-area-inset-*) (globals.css)
// para que el título no quede tapado por la hora.
export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html
      lang="es"
      className="h-full antialiased"
    >
      <body className="min-h-full flex flex-col">{children}</body>
    </html>
  );
}
