import { expect, test, vi } from 'vitest'
import { begun, NEXT, startAnew, TITLE } from './begunPage.dom.tsx'
import { surfaceHeld } from './surfaceHeld.ts'

startAnew()

const settled = () => new Promise((resolve) => setTimeout(resolve, 0))

function opened() {
  const page = begun()
  const rooms = { act: vi.fn(async (_op: string, _kind: string, _room: string) => 'room') }
  const store = { act: vi.fn(async (_op: string, _data: unknown) => 'kept') }
  const held = surfaceHeld(page.session, rooms, store)
  const live = (op: 'join' | 'leave', room: string) => held.live(op, 'board', room, null, () => undefined)
  return { ...page, rooms, store, held, live }
}

test('a surface writes nothing on the device and shares nothing before the person does something, but it reads', async () => {
  const { held, live, rooms, store, input, act } = opened()
  for (const op of ['get', 'keys', 'lock', 'unlock'] as const) await held.store(op, 'x')
  for (const op of ['change', 'clear', 'beforeSignOut'] as const) void held.store(op, 'x')
  void live('join', '1')
  const gone = expect(live('join', '2')).rejects.toThrow('left')
  await live('leave', '2')
  await settled()
  expect(store.act.mock.calls.map(([op]) => op)).toEqual(['get', 'keys', 'lock', 'unlock'])
  expect(rooms.act.mock.calls.map(([op, , room]) => [op, room])).toEqual([['leave', '2']])

  input()
  act(TITLE, 'change', 'typed')
  await settled()
  expect(store.act.mock.calls.map(([op]) => op).slice(4)).toEqual(['change', 'clear', 'beforeSignOut'])
  await gone
  expect(rooms.act.mock.calls.map(([op, , room]) => [op, room]).slice(1)).toEqual([['join', '1']])
  void held.store('change', 'y')
  void held.store('get', 'y')
  expect(store.act.mock.calls.map(([op]) => op).slice(7)).toEqual(['change', 'get'])
})

test('what a surface wanted to write is dropped with the form, and when the surface is gone', async () => {
  const ended = opened()
  void ended.held.store('change', 'x')
  ended.input()
  ended.act(NEXT, 'press')
  ended.session.endBegun()
  await settled()
  expect(ended.store.act).not.toHaveBeenCalled()

  const left = opened()
  const kept = expect(left.held.store('change', 'x')).rejects.toThrow('left')
  const joined = expect(left.live('join', '1')).rejects.toThrow('left')
  left.held.leave()
  left.input()
  left.act(TITLE, 'change', 'typed')
  await Promise.all([kept, joined])
  expect([left.store.act, left.rooms.act].map((one) => one.mock.calls.length)).toEqual([0, 0])
})
