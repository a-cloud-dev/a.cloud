import { afterEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(cleanup)

const text = (id: number, words: string): WireNode => [id, 'Text', {}, [], [words]]
const THREAD: WireNode[] = [
  [2, 'Comment', { author: 'Mira Holm', at: '2027-01-09T08:00:00Z', edited: true, quote: 'the north quay', actions: [{ id: 'edit', icon: 'edit', label: 'Edit' }], marks: [{ kind: 'tag', label: 'Team only' }] }, ['action'], [3, 4, 6]],
  text(3, 'The lamp is out.'),
  [4, 'Comment', { author: 'Pia Nord', current: true }, [], [5]],
  text(5, 'It is ordered.'),
  text(6, 'Two people agree.'),
]
const article = (name: string) => document.querySelector<HTMLElement>(`article[aria-label="${name}"]`)

test('a comment says who wrote it, when, that it was changed, and what it is about', async () => {
  await draw(THREAD)
  const mira = article('Mira Holm')
  expect(mira?.querySelector('time')?.getAttribute('dateTime')).toBe('2027-01-09T08:00:00Z')
  expect(mira?.querySelector('blockquote')?.textContent).toBe('the north quay')
  for (const words of ['edited', 'Team only', 'The lamp is out.']) expect(mira?.textContent).toContain(words)
})

test('answers stand inside it, below all it holds itself, wherever the app put them', async () => {
  await draw(THREAD)
  const answers = article('Mira Holm')?.querySelector('[data-slot="comment-answers"]')
  expect(answers?.contains(article('Pia Nord'))).toBe(true)
  expect(answers?.textContent).not.toContain('Two people agree.')
  expect(article('Mira Holm')?.textContent.indexOf('Two people agree.')).toBeLessThan(article('Mira Holm')?.textContent.indexOf('It is ordered.') ?? -1)
  expect(article('Pia Nord')?.getAttribute('aria-current')).toBe('true')
})

test('its actions are told with their id', async () => {
  const { sent } = await draw(THREAD)
  await click(article('Mira Holm')?.querySelector('button[aria-label="Edit"]') ?? null)
  expect(sent).toEqual([['action', 'edit']])
})
