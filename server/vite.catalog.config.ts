import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  publicDir: false,
  define: { "process.env.NODE_ENV": JSON.stringify("production") },
  build: {
    target: 'es2023',
    minify: 'oxc',
    sourcemap: false,
    outDir: fileURLToPath(new URL('../site/catalog/ui', import.meta.url)),
    emptyOutDir: true,
    reportCompressedSize: true,
    lib: {
      entry: fileURLToPath(new URL('./resources/js/store-ui/public-catalog.tsx', import.meta.url)),
      formats: ['es'],
      fileName: () => 'store.js',
      cssFileName: 'store',
    },
  },
})
