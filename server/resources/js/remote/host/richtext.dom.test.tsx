import { act } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { paste } from '@/ui/RichText/testing/render'
import './richtext.tsx'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(() => cleanup())

const paragraph = (text: string) => ({ type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text }] }] })

const shown = (container: HTMLElement) => vi.waitFor(() => act(async () => expect(container.querySelector('.ProseMirror, button, [role="alert"]')).not.toBeNull()))

const button = (container: HTMLElement, name: string) => [...container.querySelectorAll('button')].find((found) => found.textContent === name)

describe('formatted text of a plugin page', () => {
  test('is read, edited on a click and saved with the button', async () => {
    const view = await draw([[2, 'RichText', { label: 'Description', value: paragraph('Print arrivals') }, ['save'], []]])
    await shown(view.container)
    expect(view.container.textContent).toContain('Print arrivals')

    await click(view.container.querySelector('.ProseMirror'))
    expect(view.container.querySelector('[role="toolbar"]')).not.toBeNull()
    await click(button(view.container, 'Save'))

    expect(view.sent.map(([name]) => name)).toEqual(['save'])
    expect(JSON.stringify(view.sent[0]?.[1])).toContain('"text":"Print arrivals"')
  })

  test('without a listener it is only read', async () => {
    const view = await draw([[2, 'RichText', { label: 'Description', value: paragraph('Print arrivals') }, [], []]])
    await shown(view.container)
    await click(view.container.querySelector('.ProseMirror'))

    expect(view.container.querySelector('[role="toolbar"]')).toBeNull()
    expect(view.container.querySelector('[contenteditable="true"]')).toBeNull()
  })

  test.each([
    ['written', { label: 'Notes', value: paragraph('live') }, ['change']],
    ['read', { label: 'Minutes', value: paragraph('live'), readOnly: true }, []],
  ])('is called by its label for a screen reader, %s', async (_, props, events) => {
    const view = await draw([[2, 'RichText', props, events, []]])
    await shown(view.container)

    await vi.waitFor(() => expect(view.container.querySelector('.ProseMirror')?.getAttribute('aria-label')).toBe(props.label))
  })

  test('a document the editor does not know is not shown', async () => {
    const view = await draw([[2, 'RichText', { label: 'Description', value: { type: 'doc', content: [{ type: 'script' }] } }, ['save'], []]])
    await shown(view.container)

    expect(view.container.querySelector('[role="alert"]')).not.toBeNull()
    expect(view.container.querySelector('.ProseMirror')).toBeNull()
  })

  test('a picture from elsewhere is never loaded', async () => {
    const value = { type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'see' }, { type: 'image', attrs: { src: 'https://evil.example/p.png' } }] }] }
    const view = await draw([[2, 'RichText', { label: 'Description', value }, [], []]])
    await shown(view.container)

    expect(view.container.textContent).toContain('see')
    expect(view.container.querySelector('img')?.getAttribute('src')).toBe('')
  })

  test('an empty text that can be written offers its placeholder', async () => {
    const view = await draw([[2, 'RichText', { label: 'Comment', value: null, placeholder: 'Add a comment' }, ['save'], []]])
    await shown(view.container)

    expect(view.container.textContent).toContain('Add a comment')
  })

  test('with a change listener the editor is there at once', async () => {
    const view = await draw([[2, 'RichText', { label: 'Notes', value: paragraph('live') }, ['change'], []]])
    await shown(view.container)

    expect(view.container.querySelector('[contenteditable="true"]')?.textContent).toContain('live')
    expect(view.sent).toEqual([])
  })

  test('as a field of a form it has its label and tools, tells what is written and keeps what it does not know closed', async () => {
    const view = await draw([[2, 'RichText', { label: 'Notes', value: null, placeholder: 'Add notes', variant: 'field' }, ['change'], []]])
    await shown(view.container)
    const field = view.container.querySelector('[data-slot="field"]')
    expect(field?.querySelector('[role="group"]')?.getAttribute('aria-labelledby')).toBe(field?.querySelector('span')?.id)
    expect(field?.textContent).toContain('Notes')
    expect(field?.textContent).toContain('Add notes')
    expect([...(field?.querySelectorAll('button') ?? [])].map((found) => found.getAttribute('aria-label'))).not.toContain('Undo')
    const editor = view.container.querySelector('.ProseMirror')
    await act(async () => void paste(editor, { 'text/plain': 'Bring gloves' }))
    expect(view.sent.map(([name]) => name)).toEqual(['change'])
    expect(JSON.stringify(view.sent[0]?.[1])).toContain('Bring gloves')
    expect(field?.textContent).not.toContain('Add notes')
    expect(view.container.querySelector('.ProseMirror')).toBe(editor)

    const other = await draw([[2, 'RichText', { label: 'Notes', value: { type: 'doc', content: [{ type: 'script' }] }, variant: 'field' }, ['change'], []]])
    await shown(other.container)
    expect(other.container.querySelector('[role="alert"]')).not.toBeNull()
  })

  test('looks the same while read and while written', async () => {
    const around = async (props: object, events: string[]) => {
      const view = await draw([[2, 'RichText', { label: 'Notes', value: paragraph('same'), ...props }, events, []]])
      await shown(view.container)
      const holder = view.container.querySelector('.ProseMirror')?.parentElement
      const classes = [holder?.className, holder?.parentElement?.parentElement?.className]
      cleanup()
      return classes
    }

    expect(await around({ readOnly: true }, ['change'])).toEqual(await around({}, ['change']))
    expect(await around({}, [])).toEqual(await around({}, ['change']))
  })

  test('marks the passages that were commented and tells which one is pressed', async () => {
    const passages = [{ id: 7, quote: 'arrivals', active: true }]
    const view = await draw([[2, 'RichText', { label: 'Text', value: paragraph('Print arrivals'), readOnly: true, passages }, ['passage'], []]])
    await shown(view.container)
    const marked = view.container.querySelector('[data-comment="7"]')

    await click(marked)

    expect([marked?.textContent, view.sent]).toEqual(['arrivals', [['passage', 7]]])
  })

  test('gives every heading an address', async () => {
    const heading = (text: string) => ({ type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text }] })
    const view = await draw([[2, 'RichText', { label: 'Text', value: { type: 'doc', content: [heading('Who lies where?'), heading('Who lies where')] }, readOnly: true }, [], []]])
    await shown(view.container)

    expect([...view.container.querySelectorAll('h2')].map((found) => found.id)).toEqual(['who-lies-where', 'who-lies-where-2'])
  })
})
