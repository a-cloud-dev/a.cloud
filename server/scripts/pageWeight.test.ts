import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'
import { NAMED_BY_THE_PAGE, pageWeights } from './pageWeight'

const KB = 1024
const of = (path: string): string => `resources/js/${path}`

const manifest = {
  [of('app.tsx')]: { file: 'app.js', imports: ['_react.js'] },
  '_react.js': { file: 'react.js' },
  '_shell.js': { file: 'shell.js', imports: ['_react.js'] },
  [of('i18n/de/base.ts')]: { file: 'de.js' },
  [of('i18n/en/base.ts')]: { file: 'en.js' },
  [of('i18n/de/home.ts')]: { file: 'de-home.js' },
  [of('i18n/en/home.ts')]: { file: 'en-home.js' },
  [of('layouts/SuiteLayout.tsx')]: { file: 'layout.js', imports: ['_shell.js'] },
  [of('pages/auth/Login.tsx')]: { file: 'login.js', imports: ['_react.js'] },
  [of('pages/home/Home.tsx')]: { file: 'home.js', imports: ['_react.js'] },
}
const SIZES: Record<string, number> = { 'app.js': 10, 'react.js': 50, 'de.js': 20, 'en.js': 15, 'de-home.js': 3, 'en-home.js': 2, 'layout.js': 1, 'shell.js': 60, 'login.js': 5, 'home.js': 7 }
const weigh = (file: string): number => (SIZES[file] ?? 0) * KB

test('a page weighs what its first visit loads, every file once and in the heavier language', () => {
  expect(pageWeights(manifest, weigh)).toEqual([
    { page: 'auth/Login', kb: 85, files: 4, limit: 205 },
    { page: 'home/Home', kb: 151, files: 7, limit: 300 },
  ])
})

test('a part the page asks for by name and the build does not have is an error', () => {
  const { [of('layouts/SuiteLayout.tsx')]: _gone, ...rest } = manifest
  expect(() => pageWeights(rest, weigh)).toThrow('the build has no resources/js/layouts/SuiteLayout.tsx')
})

test('the document asks for the parts beside a page that are weighed with it', () => {
  const document = readFileSync('resources/views/app.html', 'utf8')
  const named = new Set([...document.matchAll(/"(resources\/js\/[\w/]+\.tsx?)"/g)].map(([, path]) => path))
  expect([...named].toSorted()).toEqual(NAMED_BY_THE_PAGE.toSorted())
})
