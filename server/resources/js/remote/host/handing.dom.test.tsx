import { expect, test, vi } from 'vitest'
import { ASK, begun, BOLD, carried, DANGER, FILE, FORM, KEYS, LATER, LOOSE, MORE, OTHER, PINNED, PLAIN, REFUSED, SAVE, SEARCH, SECOND, SNOOZE, TITLE, TOOL, theWorld, startAnew } from './begunPage.dom.tsx'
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

test.each([
  ['a press on a button of a toolbar', BOLD, 'press'],
  ['a press on a switch', PINNED, 'press'],
  ['a press on something that unfolds', MORE, 'press'],
  ['a submit in a toolbar', TOOL, 'press'],
  ['a search', SEARCH, 'submit'],
  ['agreeing to delete something', DANGER, 'confirm'],
  ['choosing a moment as a value', SNOOZE, 'choose'],
])('%s hands nothing over', async (_name, node, event) => {
  const { send, act, input } = begun()
  input()
  act(node, event)
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  expect(world.handOver).not.toHaveBeenCalled()
})

test('a submit in a toolbar hands nothing over by the form around it either', async () => {
  const { send, act, input } = begun()
  const bar = document.createElement('div')
  bar.setAttribute('role', 'toolbar')
  const button = bar.appendChild(document.createElement('button'))
  input(world.now, world.now, button)
  act(FORM, 'submit')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
})

test.each([
  ['agreeing to send', ASK, 'confirm'],
  ['choosing when to send, beside the button that sends', LATER, 'choose'],
])('%s hands over', async (_name, node, event) => {
  const { send, act, input } = begun()
  input()
  act(node, event)
  expect(await send('post', { files: [FILE.id] })).toEqual({})
})

test('files go with the first request of a press or not at all', async () => {
  for (const method of ['get', 'post'] as const) {
    const { send, act, input } = begun()
    input()
    act(SAVE, 'press')
    await send(method, { title: 'draft' })
    act(SAVE, 'press')
    expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
    input()
    act(SAVE, 'press')
    expect(await send('post', { files: [FILE.id] })).toEqual({})
  }
})

test('a button that does not submit in a form hands over only what it sends at once', async () => {
  for (const node of [PLAIN, LOOSE]) {
    const { send, act, input } = begun()
    input()
    act(node, 'press')
    world.now += 1500
    expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
    input()
    act(node, 'press')
    expect(await send('post', { files: [FILE.id] })).toEqual({})
  }
})

test('a request that was on its way when the button was pressed neither counts nor buys time', async () => {
  const { send, act, input } = begun()
  input()
  act(TITLE, 'change', 'typed')
  let done = () => {}
  world.call.mockImplementationOnce(() => new Promise((resolve) => (done = () => resolve({ errors: {}, value: null }))))
  const draft = send('post', { title: 'draft' })
  await vi.waitFor(() => expect(world.call).toHaveBeenCalled())
  input()
  act(PLAIN, 'press')
  world.now += 4000
  done()
  await draft
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  input()
  act(PLAIN, 'press')
  expect(await send('post', { files: [FILE.id] })).toEqual({})
})
