import { act } from 'react'
import { expect, test, vi } from 'vitest'
import type { SearchAnswer, SearchHit } from '@/types/api'
import { answerWith, draw } from '@/test-page'
import { loadLocale, setLocale } from '@/i18n'
import { Palette } from '@/features/shell/Palette'
import { openOverlay } from '@/features/shell/overlayState'
import { sought } from '@/ui/typedAhead'
import { ResultsPage } from './ResultsPage'

const chat = { id: 'chat', name: 'Chat', logo: '/apps/chat/logo.svg', apps: [] }

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<object>()), Head: () => null, usePage: () => ({ props: { installedApps: [chat] }, url: '/search/results?q=cups' }) }))

const ADDRESS = '/apps/chat/c/9b1e6d7ad17549a4?at=dc8367bce'
const hit: SearchHit = { kind: 'plugin', id: 4, title: 'Then I take food', path: ADDRESS, snippet: { text: 'We need cups', marks: [[8, 12]] }, authorId: null, authorName: null, modifiedAt: 0, score: 1, open: ADDRESS }
const found = (hits: SearchHit[]): SearchAnswer => ({ files: [], people: [], late: [], groups: [{ kind: 'plugin', hits, total: hits.length, approximate: false }], facets: { kinds: [], people: [], dates: [] }, parsed: [], semantic: false, reranked: false, tookMs: 23, nextCursor: null })

test('a hit of an app shows its title, the words, and the app with its icon, never an address', async () => {
  const page = await draw(<ResultsPage query="cups" answer={found([hit])} />)
  const row = page.querySelector('[data-hit]')

  expect(row?.getAttribute('href')).toBe(ADDRESS)
  expect([...(row?.children ?? [])].at(-1)?.textContent).toBe('Chat')
  expect(row?.textContent).toContain('Then I take food')
  expect(row?.textContent).toContain('We need cups')
  expect(row?.textContent).not.toContain('/apps/')
  expect(row?.querySelector('img')?.getAttribute('src')).toBe(chat.logo)
})

test('a hit of an app that is gone shows no address either', async () => {
  const page = await draw(<ResultsPage query="cups" answer={found([{ ...hit, path: '/apps/gone/1', open: '/apps/gone/1' }])} />)

  expect(page.querySelector('[data-hit]')?.textContent).not.toContain('/apps/')
})

test.each([
  ['en', 1, '1 result in 23 ms'],
  ['en', 2, '2 results in 23 ms'],
  ['de', 1, '1 Ergebnis in 23 ms'],
  ['de', 2, '2 Ergebnisse in 23 ms'],
] as const)('one hit is one result, in %s with %i', async (locale, count, said) => {
  await loadLocale(locale)
  setLocale(locale)
  const page = await draw(<ResultsPage query="cups" answer={found(Array.from({ length: count }, (_, id) => ({ ...hit, id })))} />)

  expect(page.textContent).toContain(said)
  setLocale('en')
})

test('the short list under the field shows title and app of a hit, never its address', async () => {
  answerWith(() => ({ status: 200, data: JSON.stringify(found([hit])) }))
  await draw(<Palette />)
  await act(async () => {
    openOverlay('palette')
    sought.set('cups')
  })
  const entry = await vi.waitFor(async () => {
    await act(async () => undefined)
    const shown = [...document.querySelectorAll('[role="option"]')].find((one) => one.textContent?.includes('Then I take food'))
    if (!shown) throw new Error('no hit yet')
    return shown
  })

  expect(entry.textContent).toBe('Then I take foodChat')
  expect(entry.querySelector('img')?.getAttribute('src')).toBe(chat.logo)
})
