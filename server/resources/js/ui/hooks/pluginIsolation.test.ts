import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { expect, test } from 'vitest'

const root = fileURLToPath(new URL('../..', import.meta.url))

function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return entry.name === 'generated' ? [] : sources(path)
    return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : []
  })
}

function using(pattern: RegExp): string[] {
  return sources(root).filter((path) => pattern.test(readFileSync(path, 'utf8'))).map((path) => relative(root, path)).sort()
}

test('the only workers are built from the core engine files, never from a plugin URL', () => {
  expect(using(/new\s+(Shared)?Worker\s*\(|serviceWorker|importScripts/)).toEqual(['ui/editor/engine/loader.ts'])
  const loader = readFileSync(join(root, 'ui/editor/engine/loader.ts'), 'utf8')
  expect(loader).toContain("import.meta.glob('../../../generated/editor/*/worker.js'")
  expect(loader).not.toMatch(/plugin|override/i)
})
