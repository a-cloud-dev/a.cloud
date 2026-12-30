import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { toast } from 'sonner'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import { speakThrough } from '@/ui/dom/snackbar'
import { SnackbarHost } from '@/ui/Snackbar'
import { cleanup, click, draw } from './testing.dom.tsx'

beforeEach(() => void speakThrough(toast))
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

const find = (selector: string) => globalThis.document.querySelector(selector)

const open = (button: Element | null | undefined) =>
  act(async () => void button?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))

const items = [
  { id: 'copy', label: 'Copy link', icon: 'link', copy: '/issues/HAR-4' },
  { id: 'delete', label: 'Delete', icon: 'trash', danger: true, separator: true },
]

const history = () => toast.getHistory().map((entry) => ('title' in entry ? entry.title : ''))

describe('actions of a plugin page', () => {
  test('a menu entry shows its colour with a name and opens further entries', async () => {
    const colours = [{ id: 'red', label: 'Red', signal: 'red', checked: true }, { id: 'work', label: 'As its calendar', signal: 'blue', signalLabel: 'Work' }]
    const view = await draw([[2, 'Menu', { label: 'More', items: [{ id: 'colour', label: 'Colour', items: colours }] }, ['choose'], []]])
    await open(view.container.querySelector('button'))
    const more = find('[role="menuitem"]')
    expect(more?.getAttribute('aria-haspopup')).toBe('menu')
    await click(more)

    const [red, work] = [...globalThis.document.querySelectorAll('[role="menuitemcheckbox"], [data-slot="menu-dot"]')]
    expect(red?.getAttribute('aria-checked')).toBe('true')
    expect(red?.querySelector('[data-slot="menu-dot"]')?.getAttribute('aria-hidden')).toBe('true')
    expect(work).toBeDefined()
    expect(find('[role="img"][aria-label="Work"]')).not.toBeNull()
    await click(red)
    expect(view.sent).toEqual([['choose', 'red']])
  })

  test('a menu entry says which was chosen', async () => {
    const view = await draw([[2, 'Menu', { label: 'More', icon: 'more', items }, ['choose'], []]])
    await open(view.container.querySelector('button[aria-label="More"]'))
    await click([...globalThis.document.querySelectorAll('[role="menuitem"]')][1])

    expect(view.sent).toEqual([['choose', 'delete']])
  })

  test('a menu with a word has the arrow of a choice, one with an icon has not', async () => {
    const word = await draw([[2, 'Menu', { label: 'Week', items }, ['choose'], []]])
    expect([word.container.querySelector('button')?.textContent, word.container.querySelectorAll('button svg').length]).toEqual(['Week', 1])
    cleanup()
    const icon = await draw([[2, 'Menu', { label: 'More', icon: 'more', items }, ['choose'], []]])
    expect(icon.container.querySelectorAll('button svg')).toHaveLength(1)
  })

  test('the host copies the whole address of a plugin link and says so', async () => {
    const written = vi.spyOn(globalThis.navigator.clipboard, 'writeText').mockResolvedValue()
    const view = await draw([[2, 'Menu', { label: 'More', items }, [], []]])
    await open(view.container.querySelector('button'))
    await click(find('[role="menuitem"]'))

    expect(written).toHaveBeenCalledWith(`${globalThis.location.origin}/apps/notes/issues/HAR-4`)
    expect(history()).toContain('Link copied')
  })

  test('the host copies a value that is no path as it is', async () => {
    const written = vi.spyOn(globalThis.navigator.clipboard, 'writeText').mockResolvedValue()
    const view = await draw([[2, 'Menu', { label: 'More', items: [{ id: 'number', label: 'Copy number', copy: '+49 30 1234567' }] }, [], []]])
    await open(view.container.querySelector('button'))
    await click(find('[role="menuitem"]'))

    expect(written).toHaveBeenCalledWith('+49 30 1234567')
    expect(history()).toContain('Copied')
  })

  test('row actions say their id, and a pressed one stays visible', async () => {
    const actions = [
      { id: 'star', icon: 'star', label: 'Star', pressed: true },
      { id: 'remove', icon: 'close', label: 'Remove', pressed: false },
    ]
    const view = await draw([
      [2, 'List', {}, [], [3]],
      [3, 'ListItem', { title: '1.0', actions }, ['action'], []],
    ])
    const [star, remove] = [...view.container.querySelectorAll('button')]
    await click(remove)

    expect(star?.getAttribute('aria-pressed')).toBe('true')
    expect(star?.closest('[data-slot="row-actions"]')).toBeNull()
    expect(remove?.closest('[data-slot="row-actions"]')?.className).toContain('absolute')
    expect(view.sent).toEqual([['action', 'remove']])
  })

  test('a confirmation names the plugin and is said again when it changes', async () => {
    const view = await draw([[2, 'Toast', { message: 'Saved' }, [], []]])
    view.update([2, 'Toast', { message: 'Deleted' }, [], []])

    expect(history()).toContain('Notes: Deleted')
  })

  test('a message with a button goes with what it stands for, one without stays to be read', async () => {
    const shown = () => toast.getToasts().map((entry) => ('title' in entry ? entry.title : ''))
    await draw([[2, 'Toast', { message: 'Tide removed', action: 'Undo' }, ['action'], []]])
    expect(shown()).toContain('Notes: Tide removed')
    cleanup()
    expect(shown()).not.toContain('Notes: Tide removed')

    await draw([[2, 'Toast', { message: 'Tide saved' }, [], []]])
    cleanup()
    expect(shown()).toContain('Notes: Tide saved')
  })

  test('the message that follows a pressed Undo stays to be read', async () => {
    const host = createRoot(globalThis.document.body.appendChild(globalThis.document.createElement('div')))
    await act(async () => {
      host.render(<SnackbarHost />)
      await import('@/ui/shadcn/sonner')
    })
    const shown = async () => {
      await act(async () => void (await new Promise((over) => setTimeout(over, 300))))
      return [...globalThis.document.querySelectorAll('[data-sonner-toast]:not([data-removed="true"])')].map((entry) => entry.querySelector('[data-title]')?.textContent)
    }
    const view = await draw([[2, 'Toast', { message: 'Buoy removed', action: 'Undo' }, ['action'], []]])
    expect(await shown()).toContain('Notes: Buoy removed')

    await click(find('[data-sonner-toast] [data-action]'))
    view.update([2, 'Toast', { message: 'Buoy is back' }, [], []])
    const followed = await shown()
    expect(followed).toContain('Notes: Buoy is back')
    expect(followed).not.toContain('Notes: Buoy removed')

    await act(async () => host.unmount())
  })

  test('a message may have a second button, which is told on its own', async () => {
    const view = await draw([[2, 'Toast', { message: 'Tide moved', action: 'Undo', second: 'Show' }, ['action', 'second'], []]])
    const told = toast.getToasts().find((entry) => 'title' in entry && entry.title === 'Notes: Tide moved')
    const second = told && 'cancel' in told ? told.cancel : undefined
    if (typeof second !== 'object' || second === null || !('onClick' in second)) throw new Error('no second button')
    expect(second.label).toBe('Show')
    Reflect.apply(second.onClick, undefined, [])
    expect(view.sent).toEqual([['second', null]])
  })

  test('a switch takes effect at once', async () => {
    const view = await draw([[2, 'Switch', { label: 'Show archived', checked: false }, ['change'], []]])
    await click(view.container.querySelector('[role="switch"]'))

    expect(view.sent).toEqual([['change', true]])
    expect(view.container.querySelector('label')?.textContent).toBe('Show archived')
    expect(view.container.querySelector('[role="switch"]')?.getAttribute('aria-checked')).toBe('true')
  })

  test('an action with a text always stands in the row, the others are in its menu', async () => {
    const view = await draw([
      [2, 'List', { label: 'Trash' }, [], [3]],
      [3, 'ListItem', { title: 'Tide tables', actions: [{ id: 'restore', icon: 'restore', label: 'Restore Tide tables', text: 'Restore' }, { id: 'drop', icon: 'trash', label: 'Delete Tide tables', danger: true }] }, ['action'], []],
    ])
    const buttons = [...view.container.querySelectorAll('button')]
    expect(buttons.map((button) => [button.getAttribute('aria-label'), button.textContent])).toEqual([['Restore Tide tables', 'Restore'], ['Actions of Tide tables', '']])
    expect(view.container.querySelector('[data-slot="row-actions"]')).toBeNull()
    await click(buttons[0])
    expect(view.sent).toEqual([['action', 'restore']])
  })

  test('a list that is loading shows the shape of its rows until there are some', async () => {
    const view = await draw([[2, 'List', { label: 'Trash', empty: 'Nothing here', loading: true }, [], []]])
    const waiting = view.container.querySelector('[role="status"]')
    expect(waiting?.getAttribute('aria-label')).toBe('Trash')
    expect(waiting?.getAttribute('aria-busy')).toBe('true')
    expect(view.container.textContent).toBe('')
    view.update([2, 'List', { label: 'Trash', empty: 'Nothing here' }, [], []])
    await act(async () => undefined)
    expect(view.container.textContent).toContain('Nothing here')
  })

  test('an empty state has its buttons', async () => {
    const view = await draw([
      [2, 'Empty', { title: 'No sprint', body: 'Plan one.', icon: 'rocket' }, [], [3]],
      [3, 'Button', {}, ['press'], ['Create sprint']],
    ])
    await click(view.container.querySelector('button'))

    expect(view.container.querySelector('h2')?.textContent).toBe('No sprint')
    expect(view.sent).toEqual([['press', null]])
  })

  test('a text field explains itself and takes the cursor', async () => {
    const view = await draw([[2, 'TextField', { label: 'Name', value: '', hint: 'Shown to everyone', autoFocus: true }, ['change'], []]])

    expect(view.container.textContent).toContain('Shown to everyone')
    expect(globalThis.document.activeElement).toBe(view.container.querySelector('input'))
  })
})
