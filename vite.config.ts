import { defineConfig } from "vite";

export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: {
    target: "es2022",
    // One page per window.
    rollupOptions: { input: ["index.html", "popup.html", "menu.html"] },
  },
});
