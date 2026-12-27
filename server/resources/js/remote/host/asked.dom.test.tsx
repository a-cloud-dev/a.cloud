import { act } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { isPageOf } from './home.ts'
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

  test('a main action in the head of a panel is the filled button and is told by its name', async () => {
    const actions = [
      { id: 'copy', label: 'Copy' },
      { id: 'save', label: 'Save', primary: true },
    ]
    const { sent } = await draw([[2, 'SidePanel', { label: 'HAR-4', actions }, ['action'], []]])
    const named = (name: string) => [...document.querySelectorAll('button')].find((button) => button.textContent === name)

    expect(named('Save')?.classList).toContain('bg-primary')
    expect(named('Copy')?.classList).not.toContain('bg-primary')
    await click(named('Save'))

    expect(sent).toEqual([['action', 'save']])
  })

  test('the head of a panel has a menu for the rest', async () => {
    const { sent } = await draw([[2, 'SidePanel', { label: 'HAR-4', menu: [{ id: 'copy', label: 'Duplicate' }, { id: 'delete', label: 'Delete', danger: true }] }, ['choose'], []]])
    const more = document.querySelector('button[aria-label="More"]')

    await act(async () => void more?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))
    await click([...document.querySelectorAll('[role="menuitem"]')].find((item) => item.textContent === 'Delete'))

    expect(sent).toEqual([['choose', 'delete']])
  })

  test('a quiet button says whether what it shows is open', async () => {
    const { container } = await draw([[2, 'Button', { variant: 'quiet', expanded: false }, ['press'], ['Guest rights']]])
    const button = container.querySelector('button')

    expect(button?.getAttribute('aria-expanded')).toBe('false')
    expect(button?.classList).toContain('font-normal')
  })

  test('a panel names its app only on a page of somebody else', async () => {
    const { sent } = await draw([[2, 'SidePanel', { label: 'HAR-4' }, [], []]])
    expect(document.body.textContent).toContain('From')
    expect([isPageOf({ id: 'notes' }, '/apps/notes'), isPageOf({ id: 'notes' }, '/apps/notes/7'), isPageOf({ id: 'notes' }, '/apps/notes-2'), isPageOf({ id: 'notes' }, '/files')]).toEqual([true, true, false, false])
    expect(sent).toEqual([])
  })

  test('a dialog says which app asks, also on the page of that app', async () => {
    history.replaceState(null, '', '/apps/notes/7')
    await draw([[2, 'Dialog', { open: true, title: 'Your password' }, ['close'], []]])

    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('From Notes')
    history.replaceState(null, '', '/')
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
