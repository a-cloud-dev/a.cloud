import { expect, test } from 'vitest'
import type { Json, WireNode } from '@a-cloud/ui/protocol'
import { later } from '@/ui/timers'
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
  const heard: [string, Json][] = []
  const attach = () => session.surface(4, (type, data) => heard.push([type, data]))
  return { session, say, heard, attach }
}

test('what waits for a surface in a window is still there after the view changed', async () => {
  const { session, say, heard, attach } = await start()
  say({ t: 'surface', i: 1, node: 4, type: 'text', data: 'first' })
  session.mount(shown('other'))
  attach()

  expect(heard).toEqual([['text', 'first']])
})

test('a window speaks to its surface also while the page is on its way to another view', async () => {
  const { session, say, heard, attach } = await start()
  attach()
  session.mount(shown('other'))
  say({ t: 'surface', i: 1, node: 4, type: 'text', data: 'late' })
  say({ t: 'surface', i: 1, node: 9, type: 'text', data: 'of the old view' })

  expect(heard).toEqual([['text', 'late']])
})
