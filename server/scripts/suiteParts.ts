import { readdirSync } from 'node:fs'
import { join, resolve } from 'node:path'

type Known = { getModuleInfo: (id: string) => { importedIds: readonly string[] } | null }
type Reach = { suite: Set<string>; elsewhere: Set<string>[]; host: Set<string>; pages: Set<string>[] }

const APP = resolve('resources/js/app.tsx')
const LAYOUT = resolve('resources/js/layouts/SuiteLayout.tsx')
const PAGES = resolve('resources/js/pages')
const HOST = ['pages/plugins/View.tsx', 'remote/host/beside.ts'].map((path) => resolve('resources/js', path))
const WITHOUT_SUITE = ['auth', 'public', 'About.tsx', 'Error.tsx']
const INDEX_OF_ALL_ICONS = 'lucide-react/dist/esm/lucide-react'

const pagesIn = (path: string): string[] => (path.endsWith('.tsx') ? [path] : readdirSync(path).map((name) => join(path, name)))
const allPages = (): string[] => readdirSync(PAGES, { recursive: true, encoding: 'utf8' }).filter((name) => name.endsWith('.tsx') && !name.includes('.test.')).map((name) => join(PAGES, name))

function reached(starts: readonly string[], known: Known): Set<string> {
  const seen = new Set<string>()
  const waiting = [...starts]
  for (let id = waiting.pop(); id !== undefined; id = waiting.pop()) {
    if (seen.has(id)) continue
    seen.add(id)
    if (!id.includes(INDEX_OF_ALL_ICONS)) waiting.push(...(known.getModuleInfo(id)?.importedIds ?? []))
  }
  return seen
}

export function suiteParts(): (id: string, known: Known) => string | null {
  let reach: Reach | undefined
  return (id, known) => {
    reach ??= {
      suite: reached([LAYOUT], known),
      elsewhere: WITHOUT_SUITE.flatMap((name) => pagesIn(join(PAGES, name))).map((page) => reached([APP, page], known)),
      host: reached(HOST, known),
      pages: allPages().filter((page) => !HOST.includes(page)).map((page) => reached([APP, page], known)),
    }
    if (id === LAYOUT || HOST.includes(id)) return null
    if (!reach.suite.has(id)) return reach.host.has(id) && !reach.pages.some((page) => page.has(id)) ? 'host' : null
    if (reach.elsewhere.every((page) => page.has(id))) return 'common'
    return reach.elsewhere.some((page) => page.has(id)) ? null : 'suite'
  }
}
