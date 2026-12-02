import { defineConfig } from 'vite';

const backend = 'http://localhost:3000';

const proxy = {
  '/api': {
    target: backend,
    changeOrigin: true,
  },
  '/healthz': {
    target: backend,
    changeOrigin: true,
  },
  '/readyz': {
    target: backend,
    changeOrigin: true,
  },
  '/swagger-ui': {
    target: backend,
    changeOrigin: true,
  },
  '/api-docs': {
    target: backend,
    changeOrigin: true,
  },
};

export default defineConfig({
  server: {
    port: 5173,
    strictPort: true,
    proxy,
  },
  preview: {
    port: 4173,
    proxy,
  },
  build: {
    target: 'es2022',
  },
});
