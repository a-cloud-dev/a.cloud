import { act } from 'react'
import { afterEach, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { HotkeyHelp } from '@/ui/HotkeyHelp'
import { globalKeys, useHotkeyDispatcher } from '@/ui/hotkeys'
import { draw as drawShell } from '@/test-page'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(cleanup)

const dialog = () => document.querySelector('[role="dialog"]')
const buttons = () => [...(dialog()?.querySelectorAll('button') ?? [])]
const button = (name: string) => buttons().find((one) => one.textContent === name)
const asking = (confirm: object, children: number[] = [], events = ['close', 'confirm']): WireNode => [2, 'Dialog', { open: true, title: 'Delete this note?', confirm }, events, children]

const enter = async (field: Element | null | undefined) => {
  if (!(field instanceof HTMLInputElement)) throw new Error('no field')
  await act(async () => field.form?.requestSubmit())
}

const says = (child: WireNode): WireNode[] => [[2, 'Dialog', { open: true, title: 'Word count' }, ['close'], [3]], child]

describe('a dialog of an app without a button of its own', () => {
  test('that only says something can be closed with a button', async () => {
    const view = await draw(says([3, 'Text', {}, [], ['1,204 words']]))
    expect(buttons().map((one) => one.textContent)).toEqual(['Close'])

    await click(button('Close'))
    expect(view.sent).toEqual([['close', null]])
    expect(dialog()).toBeNull()
  })

  test('can also be closed when it holds a control that is no button of its end', async () => {
    await draw([[2, 'Dialog', { open: true, title: 'Share', cancel: 'Done' }, ['close'], [3]], [3, 'Switch', { label: 'Pilots may read it', checked: true }, ['change'], []]])
    expect(buttons().map((one) => one.textContent)).toContain('Done')
  })

  test('leaves the buttons to the app when something in it can be pressed', async () => {
    await draw(says([3, 'Button', {}, ['press'], ['Done']]))
    expect(buttons().map((one) => one.textContent)).toEqual(['Done'])
  })
})

test('the window of keys opens and closes at the word of the app', async () => {
  const view = await draw([[2, 'KeyHelp', { open: true }, ['close'], []]])
  expect(dialog()?.textContent).toContain('Keyboard shortcuts')

  await click(buttons().at(-1))
  expect(view.sent).toEqual([['close', null]])
})

describe('a dialog of an app that asks', () => {
  test('says no in its own word when it has one', async () => {
    await draw([[2, 'Dialog', { open: true, title: 'Leave the harbour?', confirm: { label: 'Leave' }, cancel: 'Stay moored' }, ['close', 'confirm'], []]])
    expect(buttons().map((one) => one.textContent)).toEqual(['Stay moored', 'Leave'])
  })

  test('has the button it names and Cancel in the words of a.cloud', async () => {
    const view = await draw([asking({ label: 'Delete for good', danger: true })])
    expect(buttons().map((one) => one.textContent)).toEqual(['Cancel', 'Delete for good'])
    expect(dialog()?.querySelector('form')).toBeNull()

    await click(button('Delete for good'))
    expect(view.sent).toEqual([['confirm', null]])
    expect(dialog()).not.toBeNull()

    await click(button('Cancel'))
    expect(view.sent).toEqual([['confirm', null], ['close', null]])
    expect(dialog()).toBeNull()
  })

  test('confirms with Enter in a field, not while its button is off', async () => {
    const field: WireNode = [3, 'TextField', { label: 'Name', value: 'Tea' }, ['change'], []]
    const view = await draw([asking({ label: 'Save' }, [3]), field])
    await enter(dialog()?.querySelector('input'))
    expect(view.sent).toEqual([['confirm', null]])

    await view.update(asking({ label: 'Save', disabled: true }, [3]))
    expect(button('Save')?.disabled).toBe(true)
    await enter(dialog()?.querySelector('input'))
    expect(view.sent).toEqual([['confirm', null]])
  })

  test('leaves a form inside it to that form', async () => {
    const view = await draw([asking({ label: 'Close' }, [3]), [3, 'Form', {}, ['submit'], [4]], [4, 'TextField', { label: 'Name', value: 'Tea' }, ['change'], []]])
    await enter(dialog()?.querySelector('input'))
    expect(view.sent).toEqual([['submit', null]])
  })
})

function Shell() {
  useHotkeyDispatcher()
  return <HotkeyHelp onClose={() => undefined} />
}

test('a key without an action is told under its heading and stays with the surface', async () => {
  const view = await draw([
    [2, 'Row', {}, [], [3, 4, 5, 6]],
    [3, 'Hotkey', { keys: 'mod+shift+x', label: 'Strike through', group: 'Writing' }, [], []],
    [4, 'Hotkey', { keys: 'r', label: 'Reply', group: 'A message' }, [], []],
    [5, 'Hotkey', { keys: 'alt+up', label: 'Previous talk' }, [], []],
    [6, 'Hotkey', { keys: 'n', label: 'New talk' }, ['press'], []],
  ])
  await drawShell(<Shell />)

  const shown = [...document.querySelectorAll('section[aria-label]')].map((group) => [group.getAttribute('aria-label'), ...[...group.querySelectorAll('li')].map((row) => row.textContent)])
  expect(shown).toEqual([['Notes: Writing', 'Strike throughCtrl+Shift+X'], ['Notes: A message', 'ReplyR'], ['Notes', 'Previous talkAlt+↑', 'New talkN']])

  expect(globalKeys()).toEqual([])
  const pressed = ['r', 'n'].map((key) => new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
  await act(async () => pressed.forEach((event) => document.body.dispatchEvent(event)))
  expect(pressed.map((event) => event.defaultPrevented)).toEqual([false, true])
  expect(view.sent).toEqual([['press', null]])
})
