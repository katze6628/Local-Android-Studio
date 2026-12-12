import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed port in development and no external requests at runtime:
// Monaco is bundled locally (see src/lib/monaco.ts), no CDN is used.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "es2021", chunkSizeWarningLimit: 6000, outDir: "dist", emptyOutDir: true },
  worker: { format: "es" },
});
