import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { expect, test } from 'vitest'
import { en as account } from '../resources/js/i18n/en/account.ts'
import { en as assistant } from '../resources/js/i18n/en/assistant.ts'
import { en as details } from '../resources/js/i18n/en/details.ts'
import { en as drawings } from '../resources/js/i18n/en/drawings.ts'
import { en as engine } from '../resources/js/i18n/en/engine.ts'
import { en as finding } from '../resources/js/i18n/en/finding.ts'
import { en as health } from '../resources/js/i18n/en/health.ts'
import { en as home } from '../resources/js/i18n/en/home.ts'
import { en as managers } from '../resources/js/i18n/en/managers.ts'
import { en as permissions } from '../resources/js/i18n/en/permissions.ts'
import { en as results } from '../resources/js/i18n/en/results.ts'
import { en as richtext } from '../resources/js/i18n/en/richtext.ts'
import { en as store } from '../resources/js/i18n/en/store.ts'
import { en as trail } from '../resources/js/i18n/en/trail.ts'
import { textsOf } from '../resources/js/i18n/partsOfPage.ts'
import { importsOfApp } from './exports.ts'
import { cwd } from './lint.ts'

const LATE = { account, assistant, details, drawings, engine, finding, health, home, managers, permissions, results, richtext, store, trail }
const STANDS_ALONE = /^pages\/(auth|public|About|Error)/

const NOT_SAID = /^i18n\/(en\/|de\/|index|messages|serverErrors|test-setup|locale)/

const imports = importsOfApp()

const textIn = new Map([...imports.keys()].map((path) => [path, readFileSync(resolve(cwd, 'resources/js', path), 'utf8')]))
const broughtBy = (path: string): string[] => [...(textIn.get(path) ?? '').matchAll(/loadTexts\(\[([^\]]+)\]/g)].flatMap((call) => [...(call[1] ?? '').matchAll(/'(\w+)'/g)].map((part) => part[1] ?? ''))
const LATE_KEYS = Object.entries(LATE).flatMap(([part, texts]) => Object.keys(texts).map((key) => ({ part, key, named: `'${key.replace(/\.(one|other)$/, '')}'` })))
const lateIn = new Map([...textIn].map(([path, text]) => [path, LATE_KEYS.filter(({ named }) => text.includes(named))]))

type Reached = { path: string; loaded: ReadonlySet<string> }

function reachedFrom(starts: readonly string[], loaded: ReadonlySet<string>): Reached[] {
  const seen = new Map<string, Reached>()
  const waiting = starts.map((path) => ({ path, loaded }))
  for (let at = waiting.pop(); at !== undefined; at = waiting.pop()) {
    const own = new Set([...at.loaded, ...broughtBy(at.path)])
    const visit = `${at.path} ${[...own].sort().join(' ')}`
    if (seen.has(visit)) continue
    seen.set(visit, { path: at.path, loaded: own })
    const next = (imports.get(at.path) ?? []).filter((path) => !path.startsWith('pages/') && !NOT_SAID.test(path))
    waiting.push(...next.map((path) => ({ path, loaded: own })))
  }
  return [...seen.values()]
}

test('a page asks for every late text that something it can open names', () => {
  const pages = [...imports.keys()].filter((path) => path.startsWith('pages/') && !path.includes('.test.'))
  const starts = [['app.tsx'], ...pages.map((page) => (STANDS_ALONE.test(page) ? [page] : [page, 'layouts/SuiteLayout.tsx']))]
  const missing = starts.flatMap((start) => {
    const loaded = new Set<string>(textsOf((start[0] ?? '').replace(/^pages\/|\.tsx$/g, '')))
    return reachedFrom(start, loaded).flatMap(({ path, loaded: there }) => (lateIn.get(path) ?? []).filter(({ part }) => !there.has(part)).map(({ key }) => `${start[0]}: ${path} names ${key}`))
  })
  expect(pages.length).toBeGreaterThan(20)
  expect(missing).toEqual([])
})
