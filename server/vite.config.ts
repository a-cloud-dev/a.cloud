import { defineConfig } from 'vitest/config'
import react, { reactCompilerPreset } from '@vitejs/plugin-react'
import babel from '@rolldown/plugin-babel'
import tailwindcss from '@tailwindcss/vite'
import inertia from '@inertiajs/vite'
import laravel from 'laravel-vite-plugin'
import { fileURLToPath } from 'node:url'
import { compress } from './scripts/compress.ts'
import { NAMED_BY_THE_PAGE, pageWeight } from './scripts/pageWeight.ts'
import { suiteParts } from './scripts/suiteParts.ts'
import { sonnerStylesheet } from './scripts/sonnerStylesheet.ts'

export default defineConfig({
  plugins: process.env.VITEST
    ? [react()]
    : [
        laravel({ input: NAMED_BY_THE_PAGE, refresh: ['resources/views/**'], detectTls: false }),
        inertia(),
        sonnerStylesheet(),
        tailwindcss(),
        react(),
        babel({ presets: [reactCompilerPreset()] }),
        compress(),
        pageWeight(),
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
          inlineChunks: { maxSize: 150_000, maxDuplicatedSize: 600_000 },
          groups: [
            { name: 'react', test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/, priority: 30 },
            { name: suiteParts(), priority: 10, includeDependenciesRecursively: false },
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
      { extends: true, test: { name: 'node', css: { include: [/@fontsource/] }, include: ['resources/js/**/*.test.ts', 'resources/js/**/*.test.tsx', 'eslint/**/*.test.ts', 'scripts/**/*.test.ts'], exclude: ['**/node_modules/**', '**/*.wasm.test.ts', '**/*.wasm.test.tsx', '**/*.dom.test.tsx'], environment: 'node', setupFiles: ['resources/js/i18n/test-setup.ts', 'resources/js/test-head.ts', 'resources/js/ui/schedule/test-setup.ts'] } },
      { extends: true, test: { name: 'dom', include: ['resources/js/**/*.dom.test.tsx'], environment: 'happy-dom', setupFiles: ['resources/js/i18n/test-setup.ts', 'resources/js/test-head.ts'] } },
    ],
  },
})
