import { defineConfig } from 'vite'
import tailwindcss from '@tailwindcss/vite'
import react, { reactCompilerPreset } from '@vitejs/plugin-react'
import babel from '@rolldown/plugin-babel'
import { fileURLToPath } from 'node:url'

export default defineConfig({
  root: fileURLToPath(new URL('./resources/dev', import.meta.url)),
  plugins: [tailwindcss(), react(), babel({ presets: [reactCompilerPreset()] })],
  resolve: { alias: { '@': fileURLToPath(new URL('./resources/js', import.meta.url)) } },
  build: { rollupOptions: { input: ['gallery', 'components', 'elements', 'arrivals'].map((page) => fileURLToPath(new URL(`./resources/dev/${page}.html`, import.meta.url))) }, outDir: fileURLToPath(new URL('./gallery-dist', import.meta.url)), emptyOutDir: true, sourcemap: false },
  preview: { host: '127.0.0.1', port: 4041, strictPort: true },
})
