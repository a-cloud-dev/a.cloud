import { act } from 'react'
import { afterEach, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { loadLocale, setLocale } from '@/i18n'
import { NAV_SLOT, slotTarget } from '@/ui/slot'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(() => {
  cleanup()
  act(() => slotTarget(NAV_SLOT)(null))
  document.body.replaceChildren()
})

const side = (count: number): WireNode[] => [
  [2, 'NavSection', { title: 'Mail' }, [], [3]],
  [3, 'NavItem', { label: 'Inbox', to: '/', count }, [], []],
]

async function drawn(count: number) {
  const bar = document.createElement('div')
  document.body.append(bar)
  act(() => slotTarget(NAV_SLOT)(bar))
  await draw(side(count))
  return bar.querySelector('a')
}

describe('counts in the side bar of an app', () => {
  test.each([
    [999, '999'],
    [9999, '9,999'],
    [10_000, '10K'],
    [12_345, '12K'],
    [2_500_000, '2.5M'],
  ])('%i reads as %s and keeps its full number for a screen reader', async (count, shown) => {
    const link = await drawn(count)
    expect(link?.textContent).toBe(`Inbox${shown}`)
  })

  test('the separators are those of the language of the person', async () => {
    act(() => setLocale('de'))
    await loadLocale('de')
    const shown = (await drawn(1234))?.textContent
    act(() => setLocale('en'))
    expect(shown).toBe('Inbox1.234')
  })

  test('a count that cannot be shown is left out and the page stands', async () => {
    expect((await drawn(-4))?.textContent).toBe('Inbox')
  })
})
