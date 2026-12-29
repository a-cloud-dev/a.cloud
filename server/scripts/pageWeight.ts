import { existsSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import type { Plugin } from 'vite'
import { textsOf } from '../resources/js/i18n/partsOfPage.ts'

type Entry = { file: string; imports?: string[] }
type Manifest = Record<string, Entry>
type Weight = { page: string; kb: number; files: number; limit: number }

const PAGE = /^resources\/js\/pages\/(.+)\.tsx$/
const STANDS_ALONE = /^(auth|public)\/|^(About|Error)$/
export const BESIDE: Record<string, string> = {
  account: 'features/account/light.ts',
  admin: 'features/admin/light.ts',
  files: 'features/files/shellParts.ts',
  plugins: 'remote/host/beside.ts',
  store: 'features/store/shellParts.ts',
}
export const NAMED_BY_THE_PAGE = ['app.tsx', 'layouts/SuiteLayout.tsx', ...Object.values(BESIDE)].map((path) => `resources/js/${path}`)

const LANGUAGES = ['de', 'en']
const LIMIT_KB = 300
const OWN_LIMITS_KB: readonly (readonly [RegExp, number])[] = [
  [/^auth\//, 205],
  [/^plugins\/View$/, 360],
]

const source = (path: string): string => `resources/js/${path}`

function firstVisit(page: string, language: string): string[] {
  const beside = BESIDE[page.slice(0, page.indexOf('/'))]
  return [
    source('app.tsx'),
    source(`pages/${page}.tsx`),
    source(`i18n/${language}/base.ts`),
    ...textsOf(page).map((part) => source(`i18n/${language}/${part}.ts`)),
    ...(STANDS_ALONE.test(page) ? [] : [source('layouts/SuiteLayout.tsx')]),
    ...(beside === undefined ? [] : [source(beside)]),
  ]
}

function filesOf(manifest: Manifest, starts: readonly string[]): Set<string> {
  const seen = new Set<string>()
  const files = new Set<string>()
  const waiting = [...starts]
  for (let key = waiting.pop(); key !== undefined; key = waiting.pop()) {
    if (seen.has(key)) continue
    seen.add(key)
    const entry = manifest[key]
    if (!entry) throw new Error(`the build has no ${key}, so the weight of the pages is not known`)
    files.add(entry.file)
    waiting.push(...(entry.imports ?? []))
  }
  return files
}

export function pageWeights(manifest: Manifest, bytesOf: (file: string) => number): Weight[] {
  const pages = Object.keys(manifest).flatMap((key) => PAGE.exec(key)?.[1] ?? [])
  return pages.map((page) => {
    const visits = LANGUAGES.map((language) => {
      const files = [...filesOf(manifest, firstVisit(page, language))]
      return { files: files.length, kb: files.reduce((sum, file) => sum + bytesOf(file), 0) / 1024 }
    })
    const limit = OWN_LIMITS_KB.find(([which]) => which.test(page))?.[1] ?? LIMIT_KB
    return { page, limit, kb: Math.max(...visits.map(({ kb }) => kb)), files: Math.max(...visits.map(({ files }) => files)) }
  })
}

const sentBytes = (path: string): number => statSync(existsSync(`${path}.br`) ? `${path}.br` : path).size

const told = ({ page, kb, files, limit }: Weight): string => `${page.padEnd(24)} ${kb.toFixed(1).padStart(6)} KB of ${limit} in ${files} files`

export function pageWeight(): Plugin {
  let outDir = 'public/build'
  let isWritten = false
  return {
    name: 'a-cloud-page-weight',
    apply: 'build',
    configResolved(config) {
      outDir = config.build.outDir
    },
    writeBundle() {
      isWritten = true
    },
    closeBundle: {
      order: 'post',
      sequential: true,
      handler() {
        if (!isWritten) return
        const manifest: Manifest = JSON.parse(readFileSync(join(outDir, 'manifest.json'), 'utf8'))
        const weights = pageWeights(manifest, (file) => sentBytes(join(outDir, file)))
        this.info(`script of a first visit:\n${weights.map(told).join('\n')}`)
        const heavy = weights.filter(({ kb, limit }) => kb > limit)
        if (heavy.length > 0) this.error(`these pages load more script on a first visit than they may:\n${heavy.map(told).join('\n')}\nload what the page does not show at once with import(), see server/scripts/pageWeight.ts`)
      },
    },
  }
}
