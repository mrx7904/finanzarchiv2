import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { configDefaults, defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  // Tauri expects a fixed port and opens the window on it, see src-tauri/tauri.conf.json.
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/.claude/**"] },
  },
  // The working folders of agents (.claude/worktrees/) are checkouts of their own, never tests of this one.
  test: {
    exclude: [...configDefaults.exclude, ".claude/**"],
  },
  build: {
    target: "es2023",
  },
});
