import { defineConfig } from 'vitest/config'
import { fileURLToPath } from 'node:url'

export default defineConfig({
  resolve: { alias: { '@': fileURLToPath(new URL('./resources/js', import.meta.url)) } },
  test: { fsModuleCache: false, include: ['resources/js/**/*.wasm.test.ts', 'resources/js/**/*.wasm.test.tsx'], environment: 'node', testTimeout: 90_000, setupFiles: ['resources/js/i18n/test-setup.ts'] },
})
