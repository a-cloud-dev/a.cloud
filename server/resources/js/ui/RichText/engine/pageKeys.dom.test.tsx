import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { EditorState, TextSelection } from 'prosemirror-state'
import { EditorView } from 'prosemirror-view'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { useHotkeyDispatcher, useRegisterHotkeys, type Hotkey } from '@/ui/hotkeys'
import { createSchema } from '../schema'
import { editingKeymaps, ownHistory } from './keymap'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function Page({ keys }: { keys: readonly Hotkey[] }) {
  useHotkeyDispatcher()
  useRegisterHotkeys(keys)
  return null
}

let stop = () => {}

afterEach(() => {
  stop()
  stop = () => {}
  document.body.replaceChildren()
})

async function page(keys: readonly Hotkey[]) {
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Page keys={keys} />))
  stop = () => act(() => root.unmount())
}

const baseSchema = createSchema(() => '')

function editor(compact = false, list: object | null = null) {
  const doc = baseSchema.node('doc', null, [baseSchema.node('paragraph', { list }, [baseSchema.text('Hello')])])
  const host = document.createElement('div')
  document.body.append(host)
  const state = EditorState.create({ doc, plugins: editingKeymaps(ownHistory(), compact) })
  const view = new EditorView(host, { state })
  view.dispatch(state.tr.setSelection(TextSelection.create(state.doc, 3)))
  return view
}

const press = (view: EditorView, shiftKey = false) => {
  const event = new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, shiftKey, bubbles: true, cancelable: true })
  view.dom.dispatchEvent(event)
  return event
}

const hotkey = (keys: string, run: () => void): Hotkey => ({ id: keys, keys, label: keys, group: 'Mail', global: true, run })

describe('the command key with enter in a text', () => {
  test.each([
    ['mod+enter', false],
    ['mod+shift+enter', true],
  ])('%s of the page runs and the text stays', async (keys, shift) => {
    const run = vi.fn()
    await page([hotkey(keys, run)])
    const view = editor()
    const before = view.state.doc
    const event = press(view, shift)

    expect(run).toHaveBeenCalledOnce()
    expect(event.defaultPrevented).toBe(true)
    expect(view.state.doc.eq(before)).toBe(true)
  })

  test('without a key of the page it breaks the page as before', async () => {
    await page([])
    const view = editor()
    press(view)

    expect(view.state.doc.childCount).toBeGreaterThan(1)
  })
})

describe('a text that is a field among fields', () => {
  const stopped = (view: EditorView, key: string, shiftKey = false) => {
    const event = new KeyboardEvent('keydown', { key, shiftKey, bubbles: true, cancelable: true })
    view.dom.dispatchEvent(event)
    return event.defaultPrevented
  }
  const bullet = { kind: 'bullet', level: 0, text: '•', numId: 1 }

  test('Tab and Escape leave it, in a document they stay', () => {
    expect([stopped(editor(true), 'Tab'), stopped(editor(true), 'Tab', true), stopped(editor(true), 'Escape')]).toEqual([false, false, false])
    expect(stopped(editor(), 'Tab')).toBe(true)
  })

  test('in a list Tab changes the level, and Shift Tab leaves from the first', () => {
    const view = editor(true, bullet)
    expect([stopped(view, 'Tab'), stopped(view, 'Tab', true), stopped(view, 'Tab', true)]).toEqual([true, true, false])
  })
})
