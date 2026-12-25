import { act, type ReactElement } from 'react'
import { beforeEach, describe, expect, test, vi } from 'vitest'
import { EditorView } from 'prosemirror-view'
import { draw } from '@/test-page'
import { Dialog } from '../Dialog'
import { insertText } from './commands/insert'
import { TextEngine } from './engine/TextEngine'
import { RichField, type RichLabels } from './field/RichField'
import type { Source } from './field/Suggestions'
import { richTextLabels } from './labels'
import { RichText } from './RichText'

const focused = vi.spyOn(TextEngine.prototype, 'focus')
vi.spyOn(EditorView.prototype, 'coordsAtPos').mockReturnValue({ left: 0, right: 0, top: 0, bottom: 10 })

beforeEach(() => void focused.mockClear())

const labels: RichLabels = { save: '', cancel: '', placeholder: '', field: '', linkPrompt: '', toolbar: '', bold: '', italic: '', underline: '', strike: '', bullets: '', numbers: '', checks: '', heading: '', clear: '', undo: '', redo: '', link: '' }
const people = [{ id: 1, name: 'Ada' }, { id: 2, name: 'Ann' }]
const source: Source = {
  list: 'Suggestions',
  commandLabels: { h1: 'Heading 1', h2: 'Heading 2', bullets: 'Bullets', numbers: 'Numbers', checks: 'Checks', bold: 'Bold', mention: 'Mention', issue: 'Issue' },
  people: async () => people.map(({ id, name }) => ({ id: `u${id}`, label: name, text: name, userId: id })),
  issues: async () => [],
}

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 150)))
const options = () => [...document.querySelectorAll('[role="option"]')]
const active = () => options().findIndex((option) => option.getAttribute('aria-selected') === 'true')

async function open(element: ReactElement) {
  await draw(element)
  await settle()
  const engine = focused.mock.contexts.at(-1)
  if (!(engine instanceof TextEngine)) throw new Error('no editor')
  const write = async (text: string) => {
    await act(async () => void engine.exec(insertText(text)))
    await settle()
  }
  const press = async (key: string) => {
    const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })
    await act(async () => void engine.getView()?.dom.dispatchEvent(event))
    await settle()
  }
  const blocks = () => (engine.model().doc.content ?? []).map((block) => block.type)
  const mentioned = () => JSON.stringify(engine.model().doc).match(/"userId":\d+/g) ?? []
  return { write, press, blocks, mentioned }
}

const field = <RichField value={null} version="1" labels={labels} lang="en" autoFocus source={source} onSave={() => undefined} />
const page = <RichText value={null} autoFocus labels={richTextLabels((key) => key)} mentions={people} />

describe.each([['the small field', field], ['the page editor', page]])('suggestions in %s', (_name, element) => {
  test('the arrows walk the commands around the ends and enter runs the marked one', async () => {
    const editor = await open(element)
    await editor.write('/h')
    const last = options().length - 1
    expect(active()).toBe(0)

    await editor.press('ArrowUp')
    expect(active()).toBe(last)
    await editor.press('ArrowDown')
    expect(active()).toBe(0)
    await editor.press('Enter')

    expect(editor.blocks()[0]).toBe('heading')
    expect(options()).toEqual([])
  })

  test('tab takes the marked person', async () => {
    const editor = await open(element)
    await editor.write('@A')
    expect(options().map((option) => option.textContent)).toEqual(['Ada', 'Ann'])

    await editor.press('ArrowDown')
    await editor.press('Tab')

    expect(editor.mentioned()).toEqual(['"userId":2'])
    expect(options()).toEqual([])
  })

  test('the command for a mention goes on to the people', async () => {
    const editor = await open(element)
    await editor.write('/mention')
    await editor.press('Enter')

    expect(options().map((option) => option.textContent)).toEqual(['Ada', 'Ann'])
  })

  test('escape closes the list, not the dialog around it, and the next one is for the page', async () => {
    const closed = vi.fn<(open: boolean) => void>()
    const editor = await open(<Dialog open title="Note" onOpenChange={closed}>{element}</Dialog>)
    await editor.write('@A')
    expect(options()).toHaveLength(2)

    await editor.press('Escape')
    expect(options()).toEqual([])
    expect(closed).not.toHaveBeenCalled()

    await editor.press('Escape')
    expect(closed).toHaveBeenCalledWith(false)
  })
})

test('enter begins a line where nothing is found', async () => {
  const editor = await open(field)
  await editor.write('#none')
  await editor.press('Enter')

  expect(editor.blocks()).toEqual(['paragraph', 'paragraph'])
})
