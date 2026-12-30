import { expect, test } from 'vitest'
import { begun, carried, FILE, FORM, KEYS, OTHER, REFUSED, SAVE, SECOND, TITLE, theWorld, startAnew } from './begunPage.dom.tsx'
import { carry } from './carried.ts'

const world = theWorld()
startAnew()

test('files are handed over by a press on a button, once, and their references become their ids', async () => {
  const { send, act, input } = begun()
  input()
  act(TITLE, 'change', 'typed')
  await send('post', { title: 'draft' })
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  expect(world.handOver).not.toHaveBeenCalled()

  act(SAVE, 'press')
  await send('post', { title: 'Offer', files: [FILE.id] })
  await send('post', { files: [FILE.id] })
  expect(world.handOver.mock.calls).toEqual([['planner', { what: 'event', nodes: [41], from: 'letters' }]])
  expect(world.call.mock.calls[1]?.[0]).toMatchObject({ data: { title: 'Offer', files: ['41'] } })
})

test('a submit hands over as well, a script calling it does not', async () => {
  const { send, act, input } = begun()
  input()
  act(TITLE, 'change', 'typed')
  world.input.last = null
  act(FORM, 'submit')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  input()
  act(FORM, 'submit')
  expect(await send('post', { files: [FILE.id] })).toEqual({})
})

test('the keys that submit a form hand over, other keys do not', async () => {
  const { send, act, input } = begun()
  input()
  act(OTHER, 'press')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  act(KEYS, 'press')
  expect(await send('post', { files: [FILE.id] })).toEqual({})
})

test('files whose rows are not shown at the press are not handed over', async () => {
  const { send, act, input, stop } = begun()
  stop()
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  expect(world.handOver).not.toHaveBeenCalled()
})

test('all files go in one step, and a save that fails takes them back', async () => {
  const { send, act, input } = begun([FILE, SECOND])
  world.handOver.mockResolvedValueOnce([{ id: '41', isCopy: false, isNew: false }, { id: '42', isCopy: false, isNew: true }])
  world.call.mockResolvedValueOnce({ errors: { title: 'missing' }, value: undefined })
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id, SECOND.id] })).toEqual({ title: 'missing' })
  expect(world.handOver).toHaveBeenCalledWith('planner', { what: 'event', nodes: [41, 42], from: 'letters' })
  expect(world.takeBack).toHaveBeenCalledWith('planner', { links: [42], copies: [] })

  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id, SECOND.id] })).toEqual({})
  expect(world.handOver).toHaveBeenCalledTimes(2)
})

test('a refused hand-over stores nothing', async () => {
  world.handOver.mockRejectedValue(new Error('gone'))
  const { send, act, input } = begun()
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  expect(world.call).not.toHaveBeenCalled()
})

test('a second opening keeps the files of the first', async () => {
  const { session, send, act, input, mount } = begun()
  input()
  act(TITLE, 'change', 'typed')
  carry(carried('planner', [SECOND]), '/apps/planner/new')
  mount()
  expect(await send('post')).toEqual(REFUSED)
  world.now += 1000
  session.begun.rows.attach(() => [SECOND.id])
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id] })).toEqual({})
  expect(session.begun.file(SECOND.id)).toEqual(SECOND)
  expect(session.begun.file('begun-9-made-up')).toBeUndefined()
})
