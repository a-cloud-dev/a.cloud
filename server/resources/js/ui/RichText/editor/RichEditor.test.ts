import '../testing/dom'
import { act, createElement } from 'react'
import { describe, expect, test } from 'vitest'
import { compactModel } from '../engine/compact'
import { createRichEngine } from '../engine/richEngine'
import { richTextLabels } from '../labels'
import { render } from '../testing/render'
import { RichEditor, type Attached } from './RichEditor'

const labels = richTextLabels((key) => key)

function document() {
  const changes: unknown[] = []
  const rich = createRichEngine({ model: compactModel(null), label: 'text', lang: 'en', readOnly: false, compact: true, context: { tocTitle: '', childrenTitle: '', plainCode: '' }, onChange: () => void changes.push(rich), onNavigate: () => undefined })
  if (!rich) throw new Error('no engine')
  return { rich, changes, shows: () => JSON.stringify(rich.engine.getState().doc.toJSON()) }
}

function uploading() {
  const first = document()
  const pending: ((value: Attached) => void)[] = []
  const attach = () => new Promise<Attached>((resolve) => pending.push(resolve))
  const editor = (rich: typeof first.rich, editable: boolean) => createElement(RichEditor, { rich, editable, labels, attach })
  const view = render(editor(first.rich, true))
  const pick = () => {
    const input = view.host.querySelector('input[type=file]')
    if (!input) throw new Error('no picker')
    Object.defineProperty(input, 'files', { value: [new File(['x'], 'plan.png', { type: 'image/png' })], configurable: true })
    act(() => void input.dispatchEvent(new Event('change', { bubbles: true })))
  }
  const arrive = () => act(async () => pending.shift()?.({ url: 'uploads/7', name: 'plan.png', mime: 'image/png' }))
  return { ...view, first, editor, pick, arrive }
}

describe('an upload that finishes', () => {
  test('lands in the document it was started in', async () => {
    const run = uploading()
    run.pick()
    await run.arrive()
    expect(run.first.shows()).toContain('uploads/7')
    run.unmount()
  })

  test('after the editor switched to another document is dropped', async () => {
    const run = uploading()
    const second = document()
    run.pick()
    run.show(run.editor(second.rich, true))
    await run.arrive()
    expect(second.shows()).not.toContain('uploads/7')
    expect(run.first.shows()).not.toContain('uploads/7')
    expect([...run.first.changes, ...second.changes]).toEqual([])
    run.unmount()
  })

  test('after the editor was closed or made read only reports no change', async () => {
    const closed = uploading()
    closed.pick()
    closed.unmount()
    await closed.arrive()
    expect(closed.first.changes).toEqual([])

    const locked = uploading()
    locked.pick()
    locked.show(locked.editor(locked.first.rich, false))
    await locked.arrive()
    expect(locked.first.changes).toEqual([])
    locked.unmount()
  })
})
