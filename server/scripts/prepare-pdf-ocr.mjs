import { createHash } from 'node:crypto'
import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises'

const path = (name) => new URL(name, import.meta.url)
const packages = '../node_modules/'
const target = '../public/ocr/pdf/6.0.1/'
const files = [
  ['tesseract.js/dist/worker.min.js', 'worker.min.js', '38645599043239c0eb6db08a6504a92dcdc292200535f3e9339cd77c4443b842'],
  ['tesseract.js-core/tesseract-core-lstm.wasm.js', 'tesseract-core-lstm.wasm.js', '775a35df6f2ae100e02609443e6bd5cafcd07983dd6175454ca4a432a7730687'],
  ['tesseract.js-core/tesseract-core-lstm.wasm', 'tesseract-core-lstm.wasm', '220e2e87551edccb85519796a170469f8ab2a8055216789e3b8b1ada18b7bc2b'],
  ['@tesseract.js-data/deu/4.0.0_best_int/deu.traineddata.gz', 'deu.traineddata.gz', '306c4280d0cbed46fbff727486bd43b92730181bae80f56941a091f363bdf28b'],
  ['@tesseract.js-data/eng/4.0.0_best_int/eng.traineddata.gz', 'eng.traineddata.gz', '45b4cb346724ac1774f1c36f42f182b887bcdb28ebe63e6fff90ac41f3fcff91'],
]

await mkdir(path(target), { recursive: true })
for (const [source, name, sha256] of files) {
  const bytes = await readFile(path(packages + source))
  if (createHash('sha256').update(bytes).digest('hex') !== sha256) throw Error(`Invalid packaged OCR asset ${name}`)
  await writeFile(path(target + name), bytes)
}
await copyFile(path(packages + 'tesseract.js/LICENSE.md'), path(target + 'LICENSE-tesseract.js.md'))
await copyFile(path(packages + 'tesseract.js-core/LICENSE'), path(target + 'LICENSE-tesseract.js-core'))
for (const lang of ['eng', 'deu']) {
  await copyFile(path(packages + `@tesseract.js-data/${lang}/README.md`), path(target + `MODEL-${lang}.md`))
}
const marker = '../resources/js/generated/pdf-ocr/'
await mkdir(path(marker), { recursive: true })
await writeFile(path(marker + 'ready.json'), JSON.stringify({ version: '6.0.1', languages: ['deu', 'eng'] }))
