import { defineConfig } from 'vitest/config'
import react, { reactCompilerPreset } from '@vitejs/plugin-react'
import babel from '@rolldown/plugin-babel'
import tailwindcss from '@tailwindcss/vite'
import inertia from '@inertiajs/vite'
import laravel from 'laravel-vite-plugin'
import { fileURLToPath } from 'node:url'
import { compress } from './scripts/compress.ts'
import { sonnerStylesheet } from './scripts/sonnerStylesheet.ts'

export default defineConfig({
  plugins: process.env.VITEST
    ? [react()]
    : [
        laravel({ input: 'resources/js/app.tsx', refresh: ['resources/views/**'], detectTls: false }),
        inertia(),
        sonnerStylesheet(),
        tailwindcss(),
        react(),
        babel({ presets: [reactCompilerPreset()] }),
        compress(),
      ],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./resources/js', import.meta.url)),
    },
  },
  server: { host: 'localhost' },
  build: {
    target: 'es2023',
    sourcemap: false,
    chunkSizeWarningLimit: 400,
    rolldownOptions: {
      experimental: { chunkOptimization: { avoidRedundantChunkLoads: false } },
      output: {
        codeSplitting: {
          inlineChunks: { maxSize: 24000 },
          groups: [
            { name: 'react', test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/, priority: 30 },
            { name: 'inertia', test: /node_modules[\\/](@inertiajs|axios|qs|laravel-precognition|lodash)/, priority: 20 },
          ],
        },
      },
    },
  },
  test: {
    fsModuleCache: false,
    testTimeout: 90_000,
    projects: [
      { extends: true, test: { name: 'node', css: { include: [/@fontsource/] }, include: ['resources/js/**/*.test.ts', 'resources/js/**/*.test.tsx', 'eslint/**/*.test.ts'], exclude: ['**/node_modules/**', '**/*.wasm.test.ts', '**/*.wasm.test.tsx', '**/*.dom.test.tsx'], environment: 'node', setupFiles: ['resources/js/i18n/test-setup.ts', 'resources/js/test-head.ts', 'resources/js/ui/schedule/test-setup.ts'] } },
      { extends: true, test: { name: 'dom', include: ['resources/js/**/*.dom.test.tsx'], environment: 'happy-dom', setupFiles: ['resources/js/i18n/test-setup.ts', 'resources/js/test-head.ts'] } },
    ],
  },
})
