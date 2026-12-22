import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { expect, test } from 'vitest'

const root = fileURLToPath(new URL('../..', import.meta.url))

function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return sources(path)
    return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : []
  })
}

function using(pattern: RegExp): string[] {
  return sources(root).filter((path) => pattern.test(readFileSync(path, 'utf8'))).map((path) => relative(root, path)).sort()
}

test('the web app creates no workers of its own, so none can come from a plugin URL', () => {
  expect(using(/new\s+(Shared)?Worker\s*\(|serviceWorker|importScripts/)).toEqual([])
})
