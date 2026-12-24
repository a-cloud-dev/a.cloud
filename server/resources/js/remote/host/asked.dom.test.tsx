import { afterEach, describe, expect, test, vi } from 'vitest'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

const clipboard = () => {
  const writeText = vi.fn(async () => undefined)
  vi.stubGlobal('navigator', { userAgent: navigator.userAgent, platform: navigator.platform, language: 'en', clipboard: { writeText } })
  return writeText
}

const named = (name: string) => document.querySelector(`[aria-label="${name}"]`)

describe('what a page asked for', () => {
  test('a row is ticked and told, apart from pressing it', async () => {
    const { sent } = await draw([[2, 'ListItem', { title: 'Order rope', checked: false }, ['check', 'press'], []]])

    await click(named('Order rope') ?? undefined)

    expect(sent).toEqual([['check', true]])
    expect(named('Order rope')?.getAttribute('aria-checked')).toBe('true')
  })

  test('a button copies what it names and still tells the press', async () => {
    const writeText = clipboard()
    const { sent } = await draw([[2, 'IconButton', { icon: 'link', label: 'Copy link', copy: 'HAR-4' }, ['press'], []]])

    await click(named('Copy link') ?? undefined)

    expect(writeText).toHaveBeenCalledWith('HAR-4')
    expect(sent).toEqual([['press', null]])
  })

  test('the head of a panel has its buttons', async () => {
    const { sent } = await draw([[2, 'SidePanel', { label: 'HAR-4', actions: [{ id: 'open', label: 'Open on its own page' }] }, ['action'], []]])

    await click([...document.querySelectorAll('button')].find((button) => button.textContent === 'Open on its own page'))

    expect(sent).toEqual([['action', 'open']])
  })

  test('a tinted chip has a ground of its colour and no dot', async () => {
    const { container } = await draw([[2, 'StatusChip', { label: 'Done', signal: 'green', tinted: true }, [], []]])
    const chip = container.querySelector('[data-slot="status-chip"]')

    expect(chip?.classList).toContain('bg-signal-green/22')
    expect(chip?.querySelector('span.rounded-full')).toBeNull()
  })

  test('a number to send a message to is a link out', async () => {
    const { container } = await draw([[2, 'ListItem', { title: 'Mira', to: 'sms:+43660000000' }, [], []]])

    expect(container.querySelector('a')?.getAttribute('href')).toBe('sms:+43660000000')
    expect(container.querySelector('a')?.getAttribute('rel')).toBe('noopener noreferrer')
  })
})
