import { expect, test } from 'vitest'
import type { HostMessage, WireNode } from '@a-cloud/ui/protocol'
import { later } from '@/ui/timers'
import { holdPlace, releasePlace } from '@/ui/RichText/collab/leaving'
import { createEditors } from './editors.ts'
import { createSession, type Load } from './session.ts'

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }
const nodes: WireNode[] = [
  [1, 'Page', { title: 'x', unsaved: false }, [], [2]],
  [2, 'TextField', { label: 'Text', value: '' }, ['change'], []],
]

async function start() {
  let hear: Parameters<Awaited<ReturnType<Load>>>[0] | undefined
  const posted: HostMessage[] = []
  const load: Load = async () => (listener) => {
    hear = listener
    return { post: (message) => posted.push(message), destroy: () => undefined }
  }
  const session = createSession(plugin, load)
  session.mount({ view: 'home', data: {}, errors: {}, locale: 'en' })
  await new Promise<void>((resolve) => later(resolve, 0))
  const say = (message: Parameters<NonNullable<typeof hear>['message']>[0]) => hear?.message(message)
  say({ t: 'ready' })
  say({ t: 'commit', i: 1, nodes, roots: [1], ack: 0 })
  const flush = async (id: number) => {
    say({ t: 'flush', i: 1, id, node: 2 })
    await new Promise<void>((resolve) => later(resolve, 0))
    return posted.at(-1)
  }
  return { session, say, flush }
}

test('storing now is answered by the editor on the page, and refused without one', async () => {
  const { session, flush } = await start()
  expect(await flush(1)).toEqual({ t: 'visited', i: 1, id: 1, errors: { flush: 'not stored' }, value: null })

  const detach = session.editor(2, async () => ({ stored: true, value: 'text' }))
  expect(await flush(2)).toEqual({ t: 'visited', i: 1, id: 2, errors: {}, value: 'text' })

  detach()
  expect(await flush(3)).toMatchObject({ errors: { flush: 'not stored' } })
})

test('a letter the app has not answered yet counts as unsaved', async () => {
  const { session, say } = await start()
  expect(session.typing()).toBe(false)

  const letter = session.emit(2, 'change', 'a')
  session.emit(2, 'press', null)
  expect(session.typing()).toBe(true)

  say({ t: 'commit', i: 1, nodes, roots: [1], ack: letter })
  expect(session.typing()).toBe(false)
})

test('what an app writes after an editor left waits for its last words, and nothing else does', async () => {
  const leaver = { hurry: () => undefined, handOver: () => null, unsent: () => null }
  const done: string[] = []
  const editors = createEditors()
  const { wordsFirst } = editors
  const detach = editors.attach(2, async () => ({ stored: true, value: null }))
  editors.turn(() => false)

  const writing = wordsFirst('notes', 'post').then(() => done.push('written'))
  await wordsFirst('notes', 'get').then(() => done.push('read'))
  holdPlace('notes/draft/1', leaver)
  detach()
  await wordsFirst('files', 'post').then(() => done.push('other app'))
  expect(done).toEqual(['read', 'other app'])

  const shortly = { ...leaver }
  holdPlace('notes/draft/1', shortly)
  releasePlace('notes/draft/1', shortly)
  await wordsFirst('files', 'post')
  expect(done).toHaveLength(2)

  releasePlace('notes/draft/1', leaver)
  await writing
  expect(done).toEqual(['read', 'other app', 'written'])
})

test('an editor in a window that stays holds up nothing', async () => {
  const editors = createEditors()
  editors.attach(2, async () => ({ stored: true, value: null }))
  editors.turn((node) => node === 2)

  await expect(editors.wordsFirst('notes', 'post')).resolves.toBeUndefined()
})
