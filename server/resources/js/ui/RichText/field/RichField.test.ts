import '../testing/dom'
import { act, createElement } from 'react'
import { describe, expect, test } from 'vitest'
import type { DocNode } from '../model/wire'
import { click, paste, render } from '../testing/render'
import { RichField, type RichLabels } from './RichField'

const labels: RichLabels = { save: 'save', cancel: 'cancel', placeholder: 'placeholder', field: 'field', linkPrompt: 'link', toolbar: 'toolbar', bold: 'bold', italic: 'italic', underline: 'underline', strike: 'strike', bullets: 'bullets', numbers: 'numbers', checks: 'checks', heading: 'heading', clear: 'clear', undo: 'undo', redo: 'redo', link: 'linkButton' }
const doc = (text: string): DocNode => ({ type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text }] }] })

function open(value: DocNode, key = 'issue-1') {
  const saved: (DocNode | null)[] = []
  const field = (next: DocNode, version: number, record = key) => createElement(RichField, { key: record, value: next, version, labels, lang: 'en', onSave: (result) => void saved.push(result) })
  const view = render(field(value, 1))
  click(view.host.querySelector('.ProseMirror')?.parentElement)
  const editor = () => view.host.querySelector('.ProseMirror')
  const button = (name: string) => [...view.host.querySelectorAll('button')].find((found) => found.textContent === name)
  const save = async () => {
    await act(async () => {
      button('save')?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    })
  }
  return { ...view, field, saved, editor, save }
}

describe('editing a rich field', () => {
  test('the first key after opening it lands in the field', () => {
    const view = open(doc('Old'))

    expect(document.activeElement).toBe(view.editor())
  })

  test('typed text survives a reload that brings the same or a newer value', async () => {
    const view = open(doc('Old'))
    paste(view.editor(), { 'text/plain': 'typed ' })
    view.show(view.field(doc('Old'), 2))
    view.show(view.field(doc('Changed by someone else'), 3))
    expect(view.editor()?.textContent).toBe('typed Old')
    await view.save()
    expect(JSON.stringify(view.saved[0])).toContain('typed Old')
    view.unmount()
  })

  test('another record under its own key starts from its own text', () => {
    const view = open(doc('First'))
    paste(view.editor(), { 'text/plain': 'typed ' })
    view.show(view.field(doc('Second'), 1, 'issue-2'))
    expect(view.editor()?.textContent).toBe('Second')
    view.unmount()
  })
})
