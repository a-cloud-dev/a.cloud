import { afterEach, expect, test, vi } from 'vitest'
import type { GuestMessage, Json, WireNode } from '@a-cloud/ui/protocol'
import { later } from '@/ui/timers'
import { ASK_AGAIN_MS } from '../limits.ts'
import { prepareLateParts } from './lateParts.ts'
import { createSession, type Load } from './session.ts'

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }
const shown = (view: string) => ({ view, data: {}, errors: {}, locale: 'en' })
const windows: WireNode[] = [
  [1, 'Page', { title: 'x' }, [], []],
  [2, 'Windows', {}, [], [3]],
  [3, 'DockWindow', { title: 'Draft' }, [], [4]],
  [4, 'Surface', { name: 'editor', label: 'Draft' }, [], []],
]

async function start() {
  await prepareLateParts()
  let hear: Parameters<Load>[1] | undefined
  const load: Load = (_plugin, listener) => {
    hear = listener
    return { post: () => undefined, destroy: () => undefined }
  }
  const session = createSession(plugin, load)
  session.mount(shown('home'))
  await new Promise<void>((resolve) => later(resolve, 0))
  const say = (message: Parameters<NonNullable<typeof hear>['message']>[0]) => hear?.message(message)
  say({ t: 'ready' })
  say({ t: 'commit', i: 1, nodes: windows, roots: [1, 2], ack: 0 })
  const heard: [string, Json, boolean][] = []
  const attach = () => session.surface(4, (type, data, isPressed) => heard.push([type, data, isPressed]))
  return { session, say, heard, attach }
}

test('what waits for a surface in a window is still there after the view changed', async () => {
  const { session, say, heard, attach } = await start()
  say({ t: 'surface', i: 1, node: 4, type: 'text', data: 'first' })
  session.mount(shown('other'))
  attach()

  expect(heard).toEqual([['text', 'first', false]])
})

test('a window speaks to its surface also while the page is on its way to another view', async () => {
  const { session, say, heard, attach } = await start()
  attach()
  session.mount(shown('other'))
  say({ t: 'surface', i: 1, node: 4, type: 'text', data: 'late' })
  say({ t: 'surface', i: 1, node: 9, type: 'text', data: 'of the old view' })

  expect(heard).toEqual([['text', 'late', false]])
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

const pressing = (isActive: boolean) => vi.stubGlobal('navigator', { userActivation: { isActive } })
const passOn = { t: 'surface', i: 1, node: 4, type: 'ask', data: null } as const
const over = (ack: number): GuestMessage => ({ t: 'commit', i: 1, nodes: [], roots: [1, 2], ack })

test('a press is passed on once, and only by its own handler', async () => {
  const { session, say, heard, attach } = await start()
  attach()
  pressing(true)

  session.emit(1, 'press', null)
  say(passOn)
  say(passOn)
  say(over(session.sequence()))
  session.emit(1, 'press', null)
  say(over(session.sequence()))
  say(passOn)

  expect(heard.map(([, , isPressed]) => isPressed)).toEqual([true, false, false])
})

test('a press the app sits on for long is worth nothing any more', async () => {
  const { session, say, heard, attach } = await start()
  attach()
  pressing(true)
  const now = vi.spyOn(performance, 'now').mockReturnValue(1000)

  session.emit(1, 'press', null)
  now.mockReturnValue(1001 + ASK_AGAIN_MS)
  say(passOn)

  expect(heard).toEqual([['ask', null, false]])
})

test.each([
  ['a message of the drawing', 'message', true, false],
  ['a page that presses its own button', 'press', false, false],
  ['a shortcut the drawing told', 'press', true, true],
])('%s is no press', async (_, name, isActive, isByFrame) => {
  const { session, say, heard, attach } = await start()
  attach()
  pressing(isActive)
  const emit = () => void session.emit(1, name, null)

  if (isByFrame) session.byFrame(emit)
  else emit()
  say(passOn)

  expect(heard).toEqual([['ask', null, false]])
})
