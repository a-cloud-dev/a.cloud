import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'

type Entry = { file: string; imports?: string[]; css?: string[]; isEntry?: boolean }
const dir = 'public/build'
const manifest: Record<string, Entry> = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8'))
const gz = (file: string): number => gzipSync(readFileSync(join(dir, file))).length

function closure(key: string, seen = new Set<string>()): Set<string> {
  if (seen.has(key)) return seen
  seen.add(key)
  for (const next of manifest[key]?.imports ?? []) closure(next, seen)
  return seen
}

const files = (keys: Set<string>): string[] => [...keys].flatMap((key) => (manifest[key] ? [manifest[key].file] : []))
const total = (list: string[]): number => list.reduce((sum, file) => sum + gz(file), 0)
const kb = (bytes: number): string => `${(bytes / 1024).toFixed(1)} KB`

const entryKeys = closure('resources/js/app.tsx')
const entryFiles = files(entryKeys)
console.log(`entry (always loaded): ${kb(total(entryFiles))} gz`)
for (const [key, value] of Object.entries(manifest)) {
  if (!/^resources\/js\/(pages|layouts)\//.test(key)) continue
  const own = files(closure(key)).filter((file) => !entryFiles.includes(file))
  console.log(`${key.replace(/^resources\/js\/(pages\/)?/, '').padEnd(24)} +${kb(total(own)).padStart(9)}  (entry + page = ${kb(total(entryFiles) + total(own))})  ${value.file}`)
}
const css = Object.values(manifest).flatMap((entry) => entry.css ?? [])
console.log(`css total: ${kb(total([...new Set(css)]))} gz`)
