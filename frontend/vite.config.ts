import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    minify: 'esbuild',
    sourcemap: false,
  },
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:4000',
      '/sub': 'http://127.0.0.1:4000',
    },
  },
});
