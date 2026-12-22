import { act } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import './richtext.tsx'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(() => cleanup())

const words = (text: string) => ({ type: 'paragraph', content: [{ type: 'text', text }] })
const picture = { type: 'paragraph', content: [{ type: 'image', attrs: { src: 'upload:a', width: 40, height: 40, wrap: 'inline' } }] }
const cell = (type: string, content: object[]) => ({ type, attrs: { colspan: 1, rowspan: 1 }, content })

const all = {
  type: 'doc',
  content: [
    { type: 'heading', attrs: { level: 2, id: 'h1' }, content: [{ type: 'text', text: 'A heading' }] },
    { type: 'panel', attrs: { kind: 'info' }, content: [words('In the panel'), picture] },
    { type: 'expand', attrs: { open: true }, content: [{ type: 'expandTitle', content: [{ type: 'text', text: 'Folded part' }] }, words('Inside it')] },
    { type: 'toc', attrs: { items: [{ id: 'h1', text: 'A heading', level: 1 }] } },
    { type: 'codeBlock', attrs: { language: 'rust' }, content: [{ type: 'text', text: 'fn main() {}' }] },
    {
      type: 'paragraph',
      content: [
        { type: 'status', attrs: { text: 'done', color: 'green' } },
        { type: 'mention', attrs: { userId: 4, label: '@Ada' } },
        { type: 'due', attrs: { date: '2031-03-02' } },
      ],
    },
    { type: 'table', content: [{ type: 'tableRow', attrs: { header: true }, content: [cell('tableCell', [words('Head'), picture])] }] },
  ],
}

async function read(events: string[]) {
  const view = await draw([[2, 'RichText', { label: 'Page', value: all, images: [{ src: 'upload:a', file: 'f1' }] }, events, []]], { f1: '/files/f1' })
  await vi.waitFor(() => act(async () => expect(view.container.querySelector('.ProseMirror, [role="alert"]')).not.toBeNull()))
  return view.container
}

describe('reading what the editor can write', () => {
  test.each([[[]], [['change']], [['save']]] as const)('draws every part, with the listeners %j', async (events) => {
    const container = await read([...events])

    for (const text of ['In the panel', 'Folded part', 'Inside it', 'A heading', 'Contents', 'fn main', '@Ada', 'Head']) expect(container.textContent).toContain(text)
  })

  test.each([[[]], [['save']]] as const)('shows pictures in panels and tables, with the listeners %j', async (events) => {
    const container = await read([...events])

    expect([...container.querySelectorAll('img[src="/files/f1"]')]).toHaveLength(2)
  })
})
