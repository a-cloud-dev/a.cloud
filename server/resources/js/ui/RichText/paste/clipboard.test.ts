import '../testing/dom'
import { TextSelection } from 'prosemirror-state'
import { describe, expect, test } from 'vitest'
import { embeddedOnly } from '../document/images'
import { createRichEngine } from '../engine/richEngine'
import { compactModel } from '../engine/compact'
import type { DocNode } from '../model/wire'
import { paste } from '../testing/render'

const own: DocNode = {
  type: 'doc',
  content: [
    {
      type: 'paragraph',
      content: [
        { type: 'text', text: 'Ask ' },
        { type: 'mention', attrs: { userId: 7, label: 'Anna' } },
        { type: 'status', attrs: { text: 'In review', color: 'blue' } },
        { type: 'due', attrs: { date: '2026-12-24' } },
        { type: 'image', attrs: { src: 'uploads/7', alt: 'Plan', width: 120, height: 90, wrap: 'left' } },
      ],
    },
    { type: 'panel', attrs: { kind: 'warning' }, content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Careful' }] }] },
    { type: 'expand', attrs: { open: false }, content: [{ type: 'expandTitle', content: [{ type: 'text', text: 'More' }] }, { type: 'paragraph' }] },
    { type: 'fileEmbed', attrs: { name: 'plan.pdf', mime: 'application/pdf', href: '/f/9' } },
    { type: 'issueEmbed', attrs: { key: 'AB-1', title: 'Fix it', resolved: true, href: '/projects/AB/issues/AB-1' } },
    { type: 'pageBreak' },
    { type: 'paragraph' },
  ],
}

function open(value: DocNode) {
  const rich = createRichEngine({ model: compactModel(value), label: 'text', lang: 'en', readOnly: false, compact: true, context: { tocTitle: '', childrenTitle: '', plainCode: '' }, media: embeddedOnly, onChange: () => undefined, onNavigate: () => undefined })
  if (!rich) throw new Error('no engine')
  const host = globalThis.document.createElement('div')
  globalThis.document.body.append(host)
  rich.engine.attach(host)
  const target = host.querySelector('.ProseMirror')
  const cutAll = (): Record<string, string> => {
    const view = rich.engine.getView()
    if (!view) throw new Error('no view')
    const { dom, text } = view.serializeForClipboard(view.state.doc.slice(0, view.state.doc.content.size))
    rich.engine.exec((state, dispatch) => {
      dispatch?.(state.tr.delete(0, state.doc.content.size))
      return true
    })
    return { 'text/html': dom.innerHTML, 'text/plain': text }
  }
  const content = () => JSON.stringify(rich.engine.getState().doc.toJSON(), (key, entry) => (key === 'id' || key === 'kept' || key === 'comments' ? undefined : entry))
  return { engine: rich.engine, target, cutAll, content }
}

describe('cut and paste inside the editor', () => {
  test('keeps uploaded pictures, mentions, statuses, panels, dates and cards', () => {
    const view = open(own)
    const before = view.content()
    const clipboard = view.cutAll()
    expect(view.content()).not.toContain('uploads/7')
    paste(view.target, clipboard)
    expect(view.content()).toBe(before)
  })

  test('understands the slice description of a partial copy', () => {
    const view = open({ type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'one' }] }] })
    view.engine.exec((state, dispatch) => {
      dispatch?.(state.tr.setSelection(TextSelection.atEnd(state.doc)))
      return true
    })
    paste(view.target, { 'text/html': '<p data-pm-slice="0 0 []">two</p>' })
    expect(view.engine.getState().doc.childCount).toBe(2)
  })
})

describe('pasting from a foreign page', () => {
  const pasted = (html: string) => {
    const view = open({ type: 'doc', content: [{ type: 'paragraph' }] })
    paste(view.target, { 'text/html': html })
    return view.content()
  }

  test('neither loads remote pictures nor forges references to files', () => {
    const result = pasted(
      '<p><img src="https://evil.example/a.png"><img data-image="uploads/1" src="https://evil.example/b.png"><img data-image="https://evil.example/c.png"></p>' +
        '<a data-embed="file" data-name="secret.pdf" href="/f/1">s</a><a data-embed="issue" data-key="AB-1" data-title="t" href="/projects/AB/issues/AB-1">i</a>',
    )
    for (const forbidden of ['"image"', 'fileEmbed', 'issueEmbed', 'evil.example', 'uploads/1']) expect(result).not.toContain(forbidden)
  })

  test('refuses values outside the allowlist', () => {
    const result = pasted(
      '<div data-panel="x&quot; onclick"><p>a</p></div><p><span data-user="1e99">m</span><span data-status="true" data-text="t" data-color="url(x)">s</span><span data-due="javascript:1">d</span></p>',
    )
    for (const forbidden of ['panel', 'mention', 'url(x)', 'javascript', '"due"']) expect(result).not.toContain(forbidden)
  })

  test('cannot set attributes through the slice description', () => {
    const context = JSON.stringify(['panel', { kind: 'info;x:url(//evil.example)' }, 'fileEmbed', { href: '/f/1' }]).replaceAll('"', '&quot;')
    const result = pasted(`<p data-pm-slice="1 1 ${context}">x</p><p>y</p>`)
    for (const forbidden of ['evil.example', 'fileEmbed', '/f/1']) expect(result).not.toContain(forbidden)
  })
})
