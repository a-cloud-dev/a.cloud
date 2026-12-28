import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { expect, test } from 'vitest'
import { en as account } from '../resources/js/i18n/en/account.ts'
import { en as store } from '../resources/js/i18n/en/store.ts'
import { textsOf } from '../resources/js/i18n/partsOfPage.ts'
import { importsOfApp } from './exports.ts'
import { cwd } from './lint.ts'

const LATE = { account, store }
const STANDS_ALONE = /^pages\/(auth|public|About|Error)/

const imports = importsOfApp()

function reachedFrom(starts: readonly string[]): Set<string> {
  const seen = new Set<string>()
  const waiting = [...starts]
  for (let path = waiting.pop(); path !== undefined; path = waiting.pop()) {
    if (seen.has(path)) continue
    seen.add(path)
    waiting.push(...(imports.get(path) ?? []).filter((next) => !next.startsWith('pages/') && !next.startsWith('i18n/')))
  }
  return seen
}

const textIn = new Map([...imports.keys()].map((path) => [path, readFileSync(resolve(cwd, 'resources/js', path), 'utf8')]))
const isNamedIn = (path: string, key: string): boolean => textIn.get(path)?.includes(`'${key.replace(/\.(one|other)$/, '')}'`) ?? false

test('a page asks for every late text that something it can open names', () => {
  const pages = [...imports.keys()].filter((path) => path.startsWith('pages/') && !path.includes('.test.'))
  const starts = [['app.tsx'], ...pages.map((page) => (STANDS_ALONE.test(page) ? [page] : [page, 'layouts/SuiteLayout.tsx']))]
  const missing = starts.flatMap((start) => {
    const loaded = new Set<string>(textsOf((start[0] ?? '').replace(/^pages\/|\.tsx$/g, '')))
    const late = Object.entries(LATE).flatMap(([part, texts]) => (loaded.has(part) ? [] : Object.keys(texts)))
    return [...reachedFrom(start)].flatMap((path) => late.filter((key) => isNamedIn(path, key)).map((key) => `${start[0]}: ${path} names ${key}`))
  })
  expect(pages.length).toBeGreaterThan(20)
  expect(missing).toEqual([])
})
