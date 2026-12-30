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

test('files go once with a press, with the request that names them, whatever else is asked in between', async () => {
  for (const method of ['get', 'post'] as const) {
    const { send, act, input } = begun()
    input()
    act(SAVE, 'press')
    await send(method, { title: 'draft' })
    expect(await send('post', { files: [FILE.id] })).toEqual({})
    expect(world.handOver).toHaveBeenCalledTimes(1)
    world.handOver.mockClear()
  }
  const { send, act, input } = begun([FILE, SECOND])
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id] })).toEqual({})
  act(SAVE, 'press')
  expect(await send('post', { files: [SECOND.id] })).toHaveProperty('files')
})

test('an app that waits five seconds for its draft still hands over with the press, one that waits longer than half a minute does not', async () => {
  for (const node of [SAVE, PLAIN, LOOSE]) {
    const { send, act, input } = begun()
    input()
    act(TITLE, 'change', 'typed')
    let done = () => {}
    world.call.mockImplementationOnce(() => new Promise((resolve) => (done = () => resolve({ errors: {}, value: null }))))
    const draft = send('post', { title: 'draft' })
    await vi.waitFor(() => expect(world.call).toHaveBeenCalled())
    input()
    act(node, 'press')
    world.now += 5000
    done()
    await draft
    await send('get')
    expect(await send('post', { files: [FILE.id] })).toEqual({})
    world.call.mockClear()

    const late = begun()
    late.input()
    late.act(node, 'press')
    world.now += 30_000
    expect(await late.send('post', { files: [FILE.id] })).toHaveProperty('files')
    world.call.mockClear()
  }
})

test('the next press ends what a press allows, and so does typing unless a form was submitted', async () => {
  const after = async (first: number, node: number, event: string) => {
    const { send, act, input } = begun()
    input()
    act(first, 'press')
    world.now += 100
    input(world.now, world.now, null, event === 'change')
    act(node, event)
    return Object.keys(await send('post', { files: [FILE.id] }))
  }
  expect(await after(SAVE, PINNED, 'press')).toEqual(['files'])
  expect(await after(PLAIN, TITLE, 'change')).toEqual(['files'])
  expect(await after(SAVE, TITLE, 'change')).toEqual([])
})

test('of two requests at once with the same file the second waits for the first', async () => {
  const { send, act, input } = begun()
  let done = (_errors: Record<string, string>) => {}
  const slow = () => world.call.mockImplementationOnce(() => new Promise((resolve) => (done = (errors) => resolve({ errors, value: null }))))
  slow()
  input()
  act(SAVE, 'press')
  const first = send('post', { files: [FILE.id] })
  const second = send('post', { files: [FILE.id] })
  await vi.waitFor(() => expect(world.call).toHaveBeenCalledTimes(1))
  done({})
  expect([await first, await second]).toEqual([{}, {}])
  expect(world.handOver).toHaveBeenCalledTimes(1)

  const other = begun()
  slow()
  world.call.mockClear()
  other.input()
  other.act(SAVE, 'press')
  const failing = other.send('post', { files: [FILE.id] })
  const waiting = other.send('post', { files: [FILE.id] })
  await vi.waitFor(() => expect(world.call).toHaveBeenCalledTimes(1))
  done({ title: 'missing' })
  expect(await failing).toEqual({ title: 'missing' })
  expect(await waiting).toHaveProperty('files')
})
