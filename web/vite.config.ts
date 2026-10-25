import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Entwicklung: `quipu serve --port 7878` im Buch starten, dann `npm run dev` (leitet /api weiter).
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": "/src" } },
  build: { outDir: "dist", emptyOutDir: true, chunkSizeWarningLimit: 2000, modulePreload: { polyfill: false } },
  server: { proxy: { "/api": process.env.QUIPU_API ?? "http://127.0.0.1:7878" } },
  preview: { proxy: { "/api": process.env.QUIPU_API ?? "http://127.0.0.1:7878" } },
});
