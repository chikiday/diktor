import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

export default defineConfig({
  root: 'ui',
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5183, strictPort: true },
  build: {
    outDir: '../dist',
    emptyOutDir: true,
    target: 'safari16',
    rollupOptions: { input: ['ui/index.html', 'ui/overlay.html'] },
  },
})
