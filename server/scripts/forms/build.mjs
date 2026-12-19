import { build } from 'vite'
import react from '@vitejs/plugin-react'
import tailwind from '@tailwindcss/vite'
import { fileURLToPath, URL } from 'node:url'
import { writeFile } from 'node:fs/promises'

const entry = fileURLToPath(new URL('./main.tsx', import.meta.url))
const output = fileURLToPath(new URL('../../../plugins/forms/assets/form.html', import.meta.url))
const result = await build({
  configFile: false,
  plugins: [react(), tailwind()],
  define: { 'process.env.NODE_ENV': JSON.stringify('production') },
  build: {
    write: false,
    minify: true,
    cssCodeSplit: false,
    lib: { entry, formats: ['iife'], name: 'CloudForm' },
  },
})
const outputs = (Array.isArray(result) ? result : [result]).flatMap((item) => item.output)
const scripts = outputs.filter((item) => item.type === 'chunk')
const styles = outputs.filter((item) => item.type === 'asset' && item.fileName.endsWith('.css'))
if (scripts.length !== 1 || styles.length !== 1 || outputs.length !== 2) throw new Error('Expected one script and one stylesheet')
const script = scripts[0].code.replace(/<\/script/gi, '<\\/script')
const css = String(styles[0].source).replace(/<\/style/gi, '<\\/style')
await writeFile(output, '<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>a.cloud Form</title><style>' + css + '</style></head><body><div id="root"></div><script>' + script + '</script></body></html>\n')
