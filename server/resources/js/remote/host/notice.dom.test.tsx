import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { keepOpenOnToast } from '@/ui/shadcn/toasts'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

const call: WireNode = [
  2,
  'Notice',
  { title: 'Mira Okafor', text: 'calls you', avatar: { name: 'Mira Okafor' }, actions: [{ id: 'take', label: 'Answer', icon: 'phone', tone: 'primary' }, { id: 'refuse', label: 'Decline', tone: 'danger' }] },
  ['action', 'close'],
  [],
]

const host = () => document.querySelector('[data-slot="notices"]')
const button = (name: string) => [...(host()?.querySelectorAll('button') ?? [])].find((one) => one.textContent === name || one.getAttribute('aria-label') === name)

describe('a notice of an app', () => {
  test('stands above the page in a region that is read out, not in the column of the page', async () => {
    const { container } = await draw([call])

    expect(container.textContent).not.toContain('calls you')
    expect(host()?.getAttribute('aria-live')).toBe('assertive')
    expect(host()?.textContent).toContain('Mira Okafor')
    expect(host()?.textContent).toContain('calls you')
    expect(host()?.querySelector('[role="group"]')?.getAttribute('aria-label')).toBe('Mira Okafor, From Notes')
  })

  test('tells which answer was pressed, and the cross', async () => {
    const { sent } = await draw([call])

    await click(button('Answer'))
    await click(button('Decline'))
    await click(button('Close'))

    expect(sent).toEqual([
      ['action', 'take'],
      ['action', 'refuse'],
      ['close', null],
    ])
  })

  test('an answer with an address opens it and is told as well', async () => {
    const opened: unknown[] = []
    vi.stubGlobal('open', (...given: unknown[]) => void opened.push(given[0]))
    const { sent } = await draw([[2, 'Notice', { title: 'Harbour', actions: [{ id: 'join', label: 'Join', to: 'https://call.example.test/a' }] }, ['action'], []]])

    await click(button('Join'))

    expect([opened, sent]).toEqual([['https://call.example.test/a'], [['action', 'join']]])
  })

  test('goes when the page stops drawing it', async () => {
    await draw([call])
    cleanup()

    expect(host()?.textContent ?? '').toBe('')
  })

  test('pressed over an open dialog does not close the dialog', async () => {
    await draw([call])
    let kept = false

    keepOpenOnToast({ target: button('Answer') ?? null, preventDefault: () => void (kept = true) })

    expect(kept).toBe(true)
  })
})
