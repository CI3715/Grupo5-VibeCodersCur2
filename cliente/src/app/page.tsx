// Página temporal para comprobar que Next.js carga dentro de la ventana de Tauri.
// La pantalla de verificación de conexión la reemplaza (feature/interfaz).
export default function Home() {
  return (
    <main className="min-h-screen bg-slate-900 text-white flex flex-col items-center justify-center p-6">
      <h1 className="text-3xl font-bold">Cuentas Claras</h1>
      <p className="mt-2 text-slate-400">Cliente Next.js + Tauri 2 funcionando</p>
    </main>
  );
}
