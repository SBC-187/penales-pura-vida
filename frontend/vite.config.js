import { defineConfig } from "vite";

// base relativa para que funcione en GitHub Pages (https://usuario.github.io/repo/)
export default defineConfig({
  base: "./",
  build: { chunkSizeWarningLimit: 1500 },
});
