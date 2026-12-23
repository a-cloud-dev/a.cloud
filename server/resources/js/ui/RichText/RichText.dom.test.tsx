import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { toggleList } from './commands/lists'
import { createCompactEngine } from './engine/compact'
import { richTextLabels } from './labels'
import type { DocNode } from './model/wire'
import { RichField, type RichLabels } from './field/RichField'
import { RichText, type RichTextProps } from './RichText'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const fieldLabels: RichLabels = { save: 'save', cancel: 'cancel', placeholder: 'placeholder', field: 'field', linkPrompt: 'link', toolbar: 'toolbar', bold: 'bold', italic: 'italic', underline: 'underline', strike: 'strike', bullets: 'bullets', numbers: 'numbers', checks: 'checks', heading: 'heading', clear: 'clear', undo: 'undo', redo: 'redo', link: 'linkButton' }

function checklist(): DocNode {
  const engine = createCompactEngine(null, { readOnly: false, label: 'x', lang: 'en', onChange: () => undefined })
  engine.exec(toggleList('check'))
  return engine.model().doc
}

let root: Root
let host: HTMLElement

beforeEach(() => {
  host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const show = (props: Omit<RichTextProps, 'labels'>) => act(async () => root.render(<RichText {...props} labels={richTextLabels((key) => key)} />))
const editor = () => host.querySelector('[role="textbox"]')

test('it takes the keyboard when asked to', async () => {
  await show({ value: null, autoFocus: true })
  expect(document.activeElement).toBe(editor())
})

test('it leaves the keyboard alone otherwise', async () => {
  await show({ value: null })
  expect(document.activeElement).not.toBe(editor())
})

test('a reader who may tick hands on the new text and not a change', async () => {
  const onCheck = vi.fn<(value: DocNode | null) => void>()
  const onChange = vi.fn<(value: DocNode | null) => void>()
  await show({ value: checklist(), readOnly: true, onCheck, onChange })
  const box = host.querySelector('[data-check]')
  const posAt = vi.spyOn((await import('prosemirror-view')).EditorView.prototype, 'posAtCoords').mockReturnValue({ pos: 1, inside: 0, affinity: 0 })
  await act(async () => {
    box?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
  })
  expect(onCheck).toHaveBeenCalledOnce()
  expect(onChange).not.toHaveBeenCalled()
  posAt.mockRestore()
})

test('a field that is asked for the keyboard opens ready to type', async () => {
  await act(async () => root.render(<RichField value={null} version="1" labels={fieldLabels} lang="en" autoFocus onSave={() => undefined} />))
  expect(document.activeElement).toBe(editor())
})

const press = (target: Element | null, init: KeyboardEventInit) => act(async () => void target?.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init })))

test('mod+enter is left to the page in a compact text, and breaks no page', async () => {
  const onChange = vi.fn<(value: DocNode | null) => void>()
  await show({ value: null, onChange })
  const reached = vi.fn((event: KeyboardEvent) => event.defaultPrevented)
  document.addEventListener('keydown', reached)

  await press(editor(), { key: 'Enter', keyCode: 13, ctrlKey: true })
  await press(editor(), { key: 'Enter', keyCode: 13, metaKey: true })
  document.removeEventListener('keydown', reached)

  expect(reached.mock.results.map((result) => result.value)).toEqual([false, false])
  expect(onChange).not.toHaveBeenCalled()
})

test('an empty field has the edge of a field', async () => {
  await act(async () => root.render(<RichField value={null} version="1" labels={fieldLabels} lang="en" onSave={() => undefined} />))

  expect(host.querySelector('button')?.className).toContain('border-input')
})
