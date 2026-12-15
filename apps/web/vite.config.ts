import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// The host is the only authority; in development Vite proxies API and stream calls to it.
const host = process.env.SRISHTI_HOST ?? "http://127.0.0.1:8080";

export default defineConfig({
  // Relative base: the same build works at / (desktop release) and under /live/ (cluster).
  base: "./",
  plugins: [react(), tailwindcss()],
  server: {
    port: 5173,
    proxy: {
      "/v1": { target: host, ws: true },
      "/health": host,
      "/ready": host,
      "/metrics": host,
    },
  },
  build: {
    target: "es2022",
    chunkSizeWarningLimit: 2000,
  },
});
