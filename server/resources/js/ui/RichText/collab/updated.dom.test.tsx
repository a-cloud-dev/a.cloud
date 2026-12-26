import { act, createElement } from 'react'
import { TextSelection } from 'prosemirror-state'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { DocNode } from '../model/wire'
import { CollabText } from './CollabText'
import { createLiveText, type LiveText } from './live'
import { hasUnsentWords } from './leaving'
import { TestRoom } from './testing/testRoom'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const text: DocNode = { type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'The boat house needs paint' }] }] }
let roots: Root[] = []
let names = 0

const pass = (ms = 200) => act(() => vi.advanceTimersByTimeAsync(ms))

async function open(room: TestRoom, seat: string) {
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  roots = [...roots, root]
  await act(async () => root.render(createElement(CollabText, { place: 'page/1', join: room.join(seat), value: text, attach: () => () => undefined, newName: () => `n${++names}`, onSave: () => undefined })))
  await pass()
}

function writing(room: TestRoom, seat: string) {
  const live = createLiveText({ place: 'page/1', join: room.join(seat), value: () => text, onSave: () => undefined, onRefused: () => undefined, newName: () => `n${++names}` })
  live.collab.start()
  return live
}

async function shownIn(live: LiveText) {
  await pass()
  const editor = live.open()
  const engine = editor.text.rich?.engine
  engine?.attach(document.body.appendChild(document.createElement('div')))
  await pass()
  const cursor = () => engine?.getState().selection.head
  const put = (at: number) => {
    engine?.focus()
    const state = engine?.getState()
    if (state) engine?.getView()?.dispatch(state.tr.setSelection(TextSelection.create(state.doc, at)))
  }
  const type = (words: string) => {
    const state = engine?.getState()
    if (state) engine?.getView()?.dispatch(state.tr.insertText(words))
  }
  return { isBack: editor.isBack, cursor, put, type, written: () => engine?.getState().doc.textContent }
}

const updated = (room: TestRoom, seat: string) =>
  act(async () => {
    const held = room.seat(seat)
    room.seats = room.seats.filter((other) => other !== held)
    held.listen({ t: 'closed', reason: 'updated' })
  })

beforeEach(() => vi.useFakeTimers())
afterEach(async () => {
  await act(async () => roots.forEach((root) => root.unmount()))
  roots = []
  await pass(600_000)
  document.body.replaceChildren()
  vi.useRealTimers()
})

test('whoever writes when the app is updated goes on at the same place', async () => {
  const room = new TestRoom()
  const before = writing(room, 'before')
  const first = await shownIn(before)
  first.put(9)
  expect(first.cursor()).toBe(9)

  await updated(room, 'before')
  before.stop()
  const after = writing(room, 'after')
  const second = await shownIn(after)

  expect([first.isBack, second.isBack, second.cursor()]).toEqual([false, true, 9])
  after.stop()
})

test('words that were not sent yet when the app is updated are in the text afterwards', async () => {
  const room = new TestRoom()
  const before = writing(room, 'before')
  const first = await shownIn(before)
  first.put(9)
  first.type(' and')

  await updated(room, 'before')
  before.stop()
  expect(hasUnsentWords()).toBe(true)
  const after = writing(room, 'after')
  const second = await shownIn(after)
  await pass(5000)

  expect(second.written()).toBe('The boat and house needs paint')
  expect(hasUnsentWords()).toBe(false)
  after.stop()
})

test('words that were not sent yet when the page is loaded again are in the text afterwards, once', async () => {
  const room = new TestRoom()
  const first = writing(room, 'a')
  const before = await shownIn(first)
  room.seat('a').isOnline = false
  before.put(1)
  before.type('Old: ')
  await updated(room, 'a')
  window.dispatchEvent(new Event('pagehide'))

  const second = await shownIn(writing(room, 'b'))
  await pass(5_000)
  expect(second.written()).toBe('Old: The boat house needs paint')
  second.put(1)
  second.type('Very ')
  await pass(5_000)
  const third = await shownIn(writing(room, 'c'))
  expect(third.written()).toBe('Very Old: The boat house needs paint')
  first.stop()
})

test('a text that stays closed says why, but not while the page loads itself again', async () => {
  const room = new TestRoom()
  await open(room, 'before')
  const told = () => [...document.querySelectorAll('[role="status"]')].map((line) => line.textContent).join('')

  await updated(room, 'before')
  expect(told()).toBe('')
  await pass(5000)

  expect(told()).toBe('This app was updated. Reload the page to go on writing.')
})

test('whoever may no longer open the text is told at once', async () => {
  const room = new TestRoom()
  await open(room, 'before')

  await act(async () => room.seat('before').listen({ t: 'closed', reason: 'revoked' }))

  expect(document.querySelector('[role="status"]')?.textContent).toBe('You can no longer write here. Your access has changed.')
})
