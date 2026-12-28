import { defineConfig } from 'vite';

export default defineConfig({
  base: './',
  build: {
    target: 'esnext',
    outDir: 'dist',
  },
  optimizeDeps: {
    exclude: ['./src/wasm/hlbl_core.js'],
  },
  server: {
    port: 5173,
    strictPort: false,
  },
});
