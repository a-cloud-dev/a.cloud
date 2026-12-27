import { act, Profiler } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import type { Json, WireNode } from '@a-cloud/ui/protocol'
import { FileRow } from '@/ui/fileBar/FileRow'
import { useAppBar } from '@/ui/appBar'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

beforeAll(() => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: false, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))
})

let unmount = () => {}

afterEach(() => {
  act(() => unmount())
  unmount = () => {}
  cleanup()
  document.body.replaceChildren()
})

let draws = 0

function Structure() {
  const { file } = useAppBar()
  return <i>{file?.end.length}</i>
}

function Bar({ phone }: { phone: boolean }) {
  const { file } = useAppBar()
  return file ? (
    <FileRow file={file} phone={phone} field={null} lens={null} rest={[]}>
      {null}
    </FileRow>
  ) : (
    <p>a.cloud</p>
  )
}

async function drawBar(phone = false) {
  draws = 0
  const container = document.createElement('header')
  document.body.append(container)
  const root = createRoot(container)
  await act(async () =>
    root.render(
      <>
        <Bar phone={phone} />
        <Profiler id="structure" onRender={() => (draws += 1)}>
          <Structure />
        </Profiler>
      </>,
    ),
  )
  unmount = () => root.unmount()
  return container
}

const props: Json = {
  icon: 'document',
  back: { label: 'All documents' },
  start: [{ id: 'undo', label: 'Undo', icon: 'undo', keys: 'mod+z' }, { id: 'redo', label: 'Redo', icon: 'redo' }],
  end: [
    { id: 'print', label: 'Print', icon: 'print', main: true },
    { id: 'share', label: 'Share', icon: 'share', cloud: 'share' },
  ],
}

const bar = (state: Record<string, Json>, events = ['action', 'back', 'rename']): WireNode[] => [
  [2, 'FileBar', props, events, [3]],
  [3, 'FileBarState', state, [], []],
]

const button = (name: string) => [...document.querySelectorAll('button')].find((found) => (found.getAttribute('aria-label') ?? found.textContent) === name)
const open = (events?: string[]) => draw(bar({ title: 'letter.docx', status: { text: 'Saved', icon: 'accept' }, values: { undo: { disabled: true } } }, events))

test('the bar of a.cloud holds the open file and is itself again afterwards', async () => {
  const header = await drawBar()
  expect(header.textContent).toBe('a.cloud')

  await open()
  expect(header.querySelector('h1')?.textContent).toBe('letter.docx')
  expect(header.querySelector('[role="status"]')?.textContent).toBe('Saved')
  expect(header.querySelector('[data-kind="doc"]')).not.toBeNull()

  cleanup()
  expect(header.textContent).toBe('a.cloud')
})

test('buttons, back and the name tell the page', async () => {
  await drawBar()
  const { sent, update } = await open()
  expect(button('Undo')?.disabled).toBe(true)
  expect(button('Undo')?.getAttribute('aria-keyshortcuts')).toMatch(/^(Meta|Control)\+Z$/)

  await update([3, 'FileBarState', { title: 'letter.docx' }, [], []])
  await click(button('Undo'))
  await click(button('All documents'))
  await click(button('letter.docx'))
  await typeIn(document.querySelector('header input'), 'note.docx')
  await click(button('Save'))
  expect(sent).toEqual([
    ['action', 'undo'],
    ['back', null],
    ['rename', 'note.docx'],
  ])
})

test('a changed state does not draw the bar of a.cloud again', async () => {
  const header = await drawBar()
  const { update } = await open()
  const before = draws

  await update([3, 'FileBarState', { title: 'letter.docx', status: { text: 'Saving' } }, [], []])

  expect(header.querySelector('[role="status"]')?.textContent).toBe('Saving')
  expect(draws).toBe(before)
})

test('what a.cloud does with a file is offered only for a file the person may use', async () => {
  await drawBar()
  await open()
  expect([button('Print') === undefined, button('Share') === undefined]).toEqual([false, true])
})

test('on a phone undo and the main button stay, the others stand in one menu', async () => {
  await drawBar(true)
  await open()
  expect(button('Undo')?.disabled).toBe(true)
  expect(button('Redo')).toBeUndefined()
  expect(button('More')).toBeDefined()
  expect([button('Print')?.getAttribute('aria-label'), button('Print')?.textContent]).toEqual(['Print', ''])
})
