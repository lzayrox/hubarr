import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

const apiTarget = process.env.VITE_DEV_API_TARGET || 'http://localhost:3000'
const buildTarget = (process.env.VITE_TARGET || 'web').trim().toLowerCase()

export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  optimizeDeps: {
    exclude: ['jassub'],
  },
  worker: {
    format: 'es',
  },
  build: {
    target: buildTarget === 'tizen' ? 'es2018' : 'modules',
    outDir: 'dist',
    emptyOutDir: true,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (!id.includes('node_modules')) return
          if (id.includes('/hls.js/')) return 'hls'
          if (id.includes('/@lucide/vue/')) return 'icons'
          if (id.includes('/vue/') || id.includes('/@vue/') || id.includes('/vue-router/')) {
            return 'vue-vendor'
          }
        },
      },
    },
  },
  server: {
    port: 1420,
    strictPort: true,
    host: true,
    allowedHosts: ['hermes'],
    proxy: {
      '/api': apiTarget,
      '/health': apiTarget,
    },
  },
})
