import { act } from 'react'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import { safeParse } from 'valibot'
import { contract } from '@a-cloud/ui/contract'
import type { Json } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

beforeAll(async () => void (await Promise.all([import('./reactions.tsx'), import('@/ui/emoji/EmojiGrid')])), 60_000)
afterEach(cleanup)

const GIVEN: Json = [{ sign: '👍', count: 2, mine: true, people: ['Mira', 'Pia'] }, { sign: '🎉', count: 1 }]
const wire = (given: Json, events: string[], disabled = false) => [2, 'Reactions', { given, disabled }, events, []] satisfies Parameters<typeof draw>[0][number]
const named = (name: string) => document.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`)
const pick = async (sign: string) => {
  await click(named('React'))
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(named(sign)).not.toBeNull()
  })
  await click(named(sign))
}

test('a press takes back the own sign and joins one of others', async () => {
  const { sent } = await draw([wire(GIVEN, ['react'])])
  expect(named('👍 2: Mira, Pia')?.getAttribute('aria-pressed')).toBe('true')
  await click(named('👍 2: Mira, Pia'))
  await click(named('🎉 1'))
  expect(sent).toEqual([['react', { sign: '👍', given: false }], ['react', { sign: '🎉', given: true }]])
  expect(sent.every(([, detail]) => safeParse(contract.Reactions.events.react, detail).success)).toBe(true)
})

test('the picker gives any sign, and one already given is not taken back by it', async () => {
  const { sent } = await draw([wire(GIVEN, ['react'])])
  await pick('rocket')
  expect(sent).toEqual([['react', { sign: '🚀', given: true }]])
  expect(document.querySelector('[role="dialog"]')).toBeNull()
  await pick('thumbs up')
  expect(sent).toHaveLength(1)
})

test('whoever may not react reads only, and nothing given is nothing drawn', async () => {
  const { container, update } = await draw([wire(GIVEN, [])])
  expect(named('React')).toBeNull()
  expect(named('🎉 1')?.disabled).toBe(true)
  await update(wire([], []))
  expect(container.querySelectorAll('button')).toHaveLength(0)
})
