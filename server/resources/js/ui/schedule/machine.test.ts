import { describe, expect, test } from 'vitest'
import fc from 'fast-check'
import { IDLE, previewOf, reduce, type Action, type Config, type Interval, type MachineState, type Point, type Target } from './machine'

const config: Config = { snap: 15, thresholdPx: 4, minLength: 15, defaultLength: 60, dayMinutes: 1440 }
const original: Interval = { start: 600, end: 660, allDay: false }
const allDayOriginal: Interval = { start: 1440 * 3, end: 1440 * 5, allDay: true }

const pointArb: fc.Arbitrary<Point> = fc.record({
  x: fc.integer({ min: 0, max: 400 }),
  y: fc.integer({ min: 0, max: 1500 }),
  cell: fc.record({ minute: fc.integer({ min: 0, max: 1440 * 7 }), allDay: fc.boolean() }),
})

const targetArb: fc.Arbitrary<Target> = fc.oneof(
  fc.constant<Target>({ kind: 'slot' }),
  fc.constantFrom(original, allDayOriginal).map((interval): Target => ({ kind: 'event', id: 'e', interval })),
  fc.tuple(fc.constantFrom(original, allDayOriginal), fc.constantFrom<'start' | 'end'>('start', 'end')).map(([interval, edge]): Target => ({ kind: 'handle', id: 'e', interval, edge })),
)

const actionArb: fc.Arbitrary<Action> = fc.oneof(
  fc.record({ type: fc.constant<'down'>('down'), target: targetArb, point: pointArb, pointer: fc.constantFrom<'mouse' | 'touch' | 'pen'>('mouse', 'touch', 'pen') }),
  fc.record({ type: fc.constant<'move'>('move'), point: pointArb, modifiers: fc.record({ copy: fc.boolean() }) }),
  fc.record({ type: fc.constant<'up'>('up'), point: pointArb, modifiers: fc.record({ copy: fc.boolean() }) }),
  fc.constant<Action>({ type: 'longPress' }),
  fc.constant<Action>({ type: 'cancel' }),
)

function run(actions: Action[]): { state: MachineState; emits: ReturnType<typeof reduce>['emit'][] } {
  let state: MachineState = IDLE
  const emits: ReturnType<typeof reduce>['emit'][] = []
  for (const action of actions) {
    const step = reduce(state, action, config)
    state = step.state
    emits.push(step.emit)
  }
  return { state, emits }
}

function validInterval(interval: Interval): boolean {
  const length = interval.end - interval.start
  return interval.allDay ? length >= 1440 && length % 1440 === 0 : length >= config.minLength && Number.isFinite(length)
}

describe('interaction machine', () => {
  test('previews and emitted intervals are always valid', () => {
    fc.assert(
      fc.property(fc.array(actionArb, { maxLength: 60 }), (actions) => {
        let state: MachineState = IDLE
        for (const action of actions) {
          const step = reduce(state, action, config)
          state = step.state
          const preview = previewOf(state)
          if (preview) expect(validInterval(preview)).toBe(true)
          const emit = step.emit
          if (emit && (emit.kind === 'create' || emit.kind === 'move' || emit.kind === 'resize')) expect(validInterval(emit.interval)).toBe(true)
        }
      }),
      { numRuns: 500 },
    )
  })

  test('no sequence leaves the machine stuck: cancel and up always return to idle', () => {
    fc.assert(
      fc.property(fc.array(actionArb, { maxLength: 60 }), pointArb, (actions, point) => {
        const { state } = run(actions)
        expect(reduce(state, { type: 'cancel' }, config).state).toEqual(IDLE)
        expect(reduce(state, { type: 'up', point, modifiers: { copy: false } }, config).state).toEqual(IDLE)
      }),
      { numRuns: 500 },
    )
  })

  test('escape during a drag emits cancelled and never a change', () => {
    fc.assert(
      fc.property(fc.array(actionArb, { maxLength: 40 }), (actions) => {
        const { state } = run(actions)
        const step = reduce(state, { type: 'cancel' }, config)
        if (previewOf(state)) expect(step.emit).toEqual({ kind: 'cancelled' })
        else expect(step.emit).toBeNull()
      }),
    )
  })

  test('a drag that returns to the start point moves nothing', () => {
    const origin: Point = { x: 100, y: 100, cell: { minute: 620, allDay: false } }
    const target: Target = { kind: 'event', id: 'e', interval: original }
    const { emits } = run([
      { type: 'down', target, point: origin, pointer: 'mouse' },
      { type: 'move', point: { x: 100, y: 300, cell: { minute: 900, allDay: false } }, modifiers: { copy: false } },
      { type: 'move', point: origin, modifiers: { copy: false } },
      { type: 'up', point: origin, modifiers: { copy: false } },
    ])
    expect(emits[3]).toEqual({ kind: 'move', id: 'e', interval: original, copy: false })
  })

  test('creating by dragging snaps to the grid and covers the dragged range', () => {
    const down: Point = { x: 10, y: 10, cell: { minute: 541, allDay: false } }
    const up: Point = { x: 10, y: 80, cell: { minute: 618, allDay: false } }
    const { emits } = run([
      { type: 'down', target: { kind: 'slot' }, point: down, pointer: 'mouse' },
      { type: 'move', point: up, modifiers: { copy: false } },
      { type: 'up', point: up, modifiers: { copy: false } },
    ])
    expect(emits[2]).toEqual({ kind: 'create', interval: { start: 540, end: 630, allDay: false } })
  })

  test('a click on a slot is a click, not a drag', () => {
    const point: Point = { x: 10, y: 10, cell: { minute: 700, allDay: false } }
    const { emits } = run([{ type: 'down', target: { kind: 'slot' }, point, pointer: 'mouse' }, { type: 'up', point, modifiers: { copy: false } }])
    expect(emits[1]).toEqual({ kind: 'click-slot', cell: point.cell })
  })

  test('resize at both ends respects the minimum length', () => {
    const at = (minute: number): Point => ({ x: 0, y: minute, cell: { minute, allDay: false } })
    const end = run([
      { type: 'down', target: { kind: 'handle', id: 'e', interval: original, edge: 'end' }, point: at(660), pointer: 'mouse' },
      { type: 'move', point: at(300), modifiers: { copy: false } },
      { type: 'up', point: at(300), modifiers: { copy: false } },
    ]).emits[2]
    expect(end).toEqual({ kind: 'resize', id: 'e', interval: { start: 600, end: 615, allDay: false } })
    const start = run([
      { type: 'down', target: { kind: 'handle', id: 'e', interval: original, edge: 'start' }, point: at(600), pointer: 'mouse' },
      { type: 'move', point: at(1000), modifiers: { copy: false } },
      { type: 'up', point: at(1000), modifiers: { copy: false } },
    ]).emits[2]
    expect(start).toEqual({ kind: 'resize', id: 'e', interval: { start: 645, end: 660, allDay: false } })
  })

  test('moving into the all-day area converts to a one day bar and back', () => {
    const origin: Point = { x: 0, y: 0, cell: { minute: 1440 * 2 + 620, allDay: false } }
    const { emits } = run([
      { type: 'down', target: { kind: 'event', id: 'e', interval: { start: 1440 * 2 + 600, end: 1440 * 2 + 660, allDay: false } }, point: origin, pointer: 'mouse' },
      { type: 'move', point: { x: 0, y: 50, cell: { minute: 1440 * 4, allDay: true } }, modifiers: { copy: false } },
      { type: 'up', point: { x: 0, y: 50, cell: { minute: 1440 * 4, allDay: true } }, modifiers: { copy: false } },
    ])
    expect(emits[2]).toEqual({ kind: 'move', id: 'e', interval: { start: 1440 * 4, end: 1440 * 5, allDay: true }, copy: false })
  })

  test('copy modifier is reported on drop', () => {
    const origin: Point = { x: 0, y: 0, cell: { minute: 620, allDay: false } }
    const far: Point = { x: 0, y: 99, cell: { minute: 1000, allDay: false } }
    const { emits } = run([
      { type: 'down', target: { kind: 'event', id: 'e', interval: original }, point: origin, pointer: 'mouse' },
      { type: 'move', point: far, modifiers: { copy: true } },
      { type: 'up', point: far, modifiers: { copy: true } },
    ])
    expect(emits[2]).toMatchObject({ kind: 'move', copy: true, interval: { start: 975, end: 1035 } })
  })

  test('touch needs a long press and scrolling cancels the gesture', () => {
    const origin: Point = { x: 0, y: 0, cell: { minute: 620, allDay: false } }
    const far: Point = { x: 0, y: 90, cell: { minute: 900, allDay: false } }
    const scrolled = run([{ type: 'down', target: { kind: 'event', id: 'e', interval: original }, point: origin, pointer: 'touch' }, { type: 'move', point: far, modifiers: { copy: false } }])
    expect(scrolled.state).toEqual(IDLE)
    const held = run([
      { type: 'down', target: { kind: 'event', id: 'e', interval: original }, point: origin, pointer: 'touch' },
      { type: 'longPress' },
      { type: 'move', point: far, modifiers: { copy: false } },
      { type: 'up', point: far, modifiers: { copy: false } },
    ])
    expect(held.emits[3]).toMatchObject({ kind: 'move', interval: { start: 885 } })
  })
})
