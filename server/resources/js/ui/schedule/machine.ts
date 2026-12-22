export type Interval = { start: number; end: number; allDay: boolean }
export type Cell = { minute: number; allDay: boolean }
export type Point = { x: number; y: number; cell: Cell }
export type Modifiers = { copy: boolean }
export type PointerKind = 'mouse' | 'touch' | 'pen'

export type Target =
  | { kind: 'slot' }
  | { kind: 'event'; id: string; interval: Interval }
  | { kind: 'handle'; id: string; interval: Interval; edge: 'start' | 'end' }

export type Config = {
  snap: number
  thresholdPx: number
  minLength: number
  defaultLength: number
  dayMinutes: number
}

export type MachineState =
  | { kind: 'idle' }
  | { kind: 'pressed'; target: Target; origin: Point; pointer: PointerKind; armed: boolean }
  | { kind: 'creating'; anchor: number; allDay: boolean; preview: Interval }
  | { kind: 'moving'; id: string; origin: Point; base: Interval; preview: Interval; copy: boolean }
  | { kind: 'resizing'; id: string; edge: 'start' | 'end'; base: Interval; preview: Interval }

export type Action =
  | { type: 'down'; target: Target; point: Point; pointer: PointerKind }
  | { type: 'move'; point: Point; modifiers: Modifiers }
  | { type: 'up'; point: Point; modifiers: Modifiers }
  | { type: 'longPress' }
  | { type: 'cancel' }

export type Emit =
  | { kind: 'click-slot'; cell: Cell }
  | { kind: 'click-event'; id: string }
  | { kind: 'create'; interval: Interval }
  | { kind: 'move'; id: string; interval: Interval; copy: boolean }
  | { kind: 'resize'; id: string; interval: Interval }
  | { kind: 'cancelled' }

export type Step = { state: MachineState; emit: Emit | null }

export const IDLE: MachineState = { kind: 'idle' }

const stay = (state: MachineState): Step => ({ state, emit: null })

export function snapTo(value: number, step: number): number {
  return Math.round(value / step) * step
}

function floorTo(value: number, step: number): number {
  return Math.floor(value / step) * step
}

function createPreview(anchor: number, minute: number, allDay: boolean, config: Config): Interval {
  if (allDay) {
    const a = floorTo(anchor, config.dayMinutes)
    const b = floorTo(minute, config.dayMinutes)
    return { start: Math.min(a, b), end: Math.max(a, b) + config.dayMinutes, allDay: true }
  }
  const a = floorTo(anchor, config.snap)
  const b = floorTo(minute, config.snap)
  if (a === b) return { start: a, end: a + config.defaultLength, allDay: false }
  const start = Math.min(a, b)
  const end = Math.max(a, b) + config.snap
  return { start, end: Math.max(end, start + config.minLength), allDay: false }
}

function movePreview(base: Interval, origin: Point, point: Point, config: Config): Interval {
  const length = base.end - base.start
  if (base.allDay !== point.cell.allDay) {
    if (point.cell.allDay) {
      const start = floorTo(point.cell.minute, config.dayMinutes)
      return { start, end: start + Math.max(config.dayMinutes, Math.ceil(length / config.dayMinutes) * config.dayMinutes), allDay: true }
    }
    const start = floorTo(point.cell.minute, config.snap)
    return { start, end: start + Math.min(length, config.defaultLength), allDay: false }
  }
  const step = base.allDay ? config.dayMinutes : config.snap
  const delta = base.allDay
    ? Math.round((point.cell.minute - origin.cell.minute) / step) * step
    : snapTo(point.cell.minute - origin.cell.minute, step)
  return { start: base.start + delta, end: base.start + delta + length, allDay: base.allDay }
}

function resizePreview(base: Interval, edge: 'start' | 'end', minute: number, config: Config): Interval {
  if (base.allDay) {
    const day = floorTo(minute, config.dayMinutes)
    if (edge === 'end') return { ...base, end: Math.max(base.start + config.dayMinutes, day + config.dayMinutes) }
    return { ...base, start: Math.min(base.end - config.dayMinutes, day) }
  }
  if (edge === 'end') return { ...base, end: Math.max(base.start + config.minLength, snapTo(minute, config.snap)) }
  return { ...base, start: Math.min(base.end - config.minLength, snapTo(minute, config.snap)) }
}

function distance(a: Point, b: Point): number {
  return Math.hypot(a.x - b.x, a.y - b.y)
}

function begin(state: Extract<MachineState, { kind: 'pressed' }>, point: Point, config: Config): MachineState {
  const { target, origin } = state
  if (target.kind === 'slot') {
    return { kind: 'creating', anchor: origin.cell.minute, allDay: origin.cell.allDay, preview: createPreview(origin.cell.minute, point.cell.minute, origin.cell.allDay, config) }
  }
  if (target.kind === 'event') {
    return { kind: 'moving', id: target.id, origin, base: target.interval, preview: movePreview(target.interval, origin, point, config), copy: false }
  }
  return { kind: 'resizing', id: target.id, edge: target.edge, base: target.interval, preview: resizePreview(target.interval, target.edge, point.cell.minute, config) }
}

function finish(state: MachineState, copy: boolean): Emit | null {
  switch (state.kind) {
    case 'creating':
      return { kind: 'create', interval: state.preview }
    case 'moving':
      return { kind: 'move', id: state.id, interval: state.preview, copy }
    case 'resizing':
      return { kind: 'resize', id: state.id, interval: state.preview }
    case 'pressed':
      if (state.target.kind === 'slot') return { kind: 'click-slot', cell: state.origin.cell }
      return { kind: 'click-event', id: state.target.id }
    case 'idle':
      return null
  }
}

function onMove(state: MachineState, point: Point, modifiers: Modifiers, config: Config): Step {
  switch (state.kind) {
    case 'idle':
      return stay(state)
    case 'pressed':
      if (state.pointer === 'touch' && !state.armed) return distance(point, state.origin) > config.thresholdPx ? stay(IDLE) : stay(state)
      if (distance(point, state.origin) < config.thresholdPx && !state.armed) return stay(state)
      return stay(begin(state, point, config))
    case 'creating':
      return stay({ ...state, preview: createPreview(state.anchor, point.cell.minute, state.allDay, config) })
    case 'moving':
      return stay({ ...state, preview: movePreview(state.base, state.origin, point, config), copy: modifiers.copy })
    case 'resizing':
      return stay({ ...state, preview: resizePreview(state.base, state.edge, point.cell.minute, config) })
  }
}

export function reduce(state: MachineState, action: Action, config: Config): Step {
  switch (action.type) {
    case 'down':
      return stay({ kind: 'pressed', target: action.target, origin: action.point, pointer: action.pointer, armed: false })
    case 'move':
      return onMove(state, action.point, action.modifiers, config)
    case 'longPress':
      return state.kind === 'pressed' && state.pointer === 'touch' ? stay(begin({ ...state, armed: true }, state.origin, config)) : stay(state)
    case 'up': {
      if (state.kind === 'idle') return stay(IDLE)
      const settled = state.kind === 'pressed' ? state : onMove(state, action.point, action.modifiers, config).state
      if (state.kind === 'pressed' && state.pointer === 'touch' && !state.armed && state.target.kind === 'slot') return { state: IDLE, emit: finish(state, false) }
      return { state: IDLE, emit: finish(settled, action.modifiers.copy) }
    }
    case 'cancel':
      return { state: IDLE, emit: state.kind === 'idle' || state.kind === 'pressed' ? null : { kind: 'cancelled' } }
  }
}

export function previewOf(state: MachineState): Interval | null {
  return state.kind === 'creating' || state.kind === 'moving' || state.kind === 'resizing' ? state.preview : null
}

export function isDragging(state: MachineState): boolean {
  return previewOf(state) !== null
}
