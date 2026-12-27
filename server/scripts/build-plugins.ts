import { copyFileSync, readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { build } from 'vite'

const root = fileURLToPath(new URL('../', import.meta.url))
const source = `${root}resources/e2e-plugins/plugins/`
const out = `${root}public/build/plugin-fixtures`

for (const file of readdirSync(source)) {
  const name = file.replace(/\.(tsx|js)$/, '')
  if (file.endsWith('.js')) continue
  await build({
    configFile: false,
    root,
    logLevel: 'warn',
    publicDir: false,
    define: { 'process.env.NODE_ENV': '"production"' },
    oxc: { jsx: { runtime: 'automatic', development: false } },
    build: { outDir: out, emptyOutDir: false, target: 'es2023', lib: { entry: `${source}${file}`, formats: ['iife'], name: 'plugin', fileName: () => `${name}.js` } },
  })
}
for (const name of ['looks', 'chosen'])
  await build({
    configFile: false,
    root,
    logLevel: 'warn',
    publicDir: false,
    build: { outDir: `${out}/surfaces`, emptyOutDir: false, target: 'es2023', lib: { entry: `${root}resources/e2e-plugins/surface/${name}.ts`, formats: ['es'], fileName: () => `${name}.js`, cssFileName: name } },
  })
for (const file of readdirSync(source)) if (file.endsWith('.js')) copyFileSync(`${source}${file}`, `${out}/${file}`)
