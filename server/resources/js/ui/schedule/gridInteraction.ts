import { useRef, useState, useSyncExternalStore, type PointerEvent as ReactPointerEvent, type RefObject } from 'react'
import { createMachineStore, type MachineStore } from './machineStore'
import { isDragging, type Cell, type Emit, type Interval, type MachineState, type Point, type Target } from './machine'
import { intervalOfSpan, type Item } from './items'
import { useAutoScroll } from '../hooks/useAutoScroll'
import { useHotkeys } from '../hooks/useHotkeys'
import { useTouchLock } from '../hooks/useTouchLock'
import { later } from '../timers'
import { machineConfig } from './geometry'

const LONG_PRESS_MS = 420

type Params = {
  zone: string
  hourHeight: number
  items: ReadonlyMap<string, Item>
  canCreate: boolean
  canChange: boolean
  rootRef: RefObject<HTMLDivElement | null>
  scrollRef: RefObject<HTMLDivElement | null> | null
  topInset: () => number
  cellAt: (clientX: number, clientY: number, state: MachineState) => Cell
  onEmit: (emit: Emit, at: { x: number; y: number }) => void
}

export type GridInteraction = {
  store: MachineStore
  handlers: {
    onPointerDown: (event: ReactPointerEvent<HTMLElement>) => void
    onPointerMove: (event: ReactPointerEvent<HTMLElement>) => void
    onPointerUp: (event: ReactPointerEvent<HTMLElement>) => void
    onPointerCancel: () => void
  }
}

function targetOf(element: Element | null, params: Params): Target | 'readonly' | null {
  const eventElement = element?.closest('[data-occ]')
  const id = eventElement?.getAttribute('data-occ')
  if (!id) return params.canCreate ? { kind: 'slot' } : null
  const item = params.items.get(id)
  if (!item) return null
  if (!item.entry.editable || !params.canChange) return 'readonly'
  const interval = intervalOfSpan(item.entry, params.zone)
  const handle = element?.closest('[data-handle]')?.getAttribute('data-handle')
  if (handle === 'start' || handle === 'end') return { kind: 'handle', id, interval, edge: handle }
  return { kind: 'event', id, interval }
}

export function useGridInteraction(params: Params): GridInteraction {
  const [store] = useState(createMachineStore)
  const idleScroll = useRef<HTMLElement | null>(null)
  const pointerY = useRef(0)
  const lastPoint = useRef<{ x: number; y: number; copy: boolean } | null>(null)
  const readonlyPress = useRef<string | null>(null)
  const cancelPress = useRef<() => void>(() => undefined)
  const locked = useRef(false)
  const dragging = useSyncExternalStore(store.subscribe, () => isDragging(store.get()), () => false)
  const config = machineConfig(params.hourHeight)

  const cellAt = (clientX: number, clientY: number): Cell => params.cellAt(clientX, clientY, store.get())

  const pointOf = (event: ReactPointerEvent<HTMLElement>): Point => ({ x: event.clientX, y: event.clientY, cell: cellAt(event.clientX, event.clientY) })

  const run = (action: Parameters<MachineStore['dispatch']>[0], at: { x: number; y: number }) => {
    const emit = store.dispatch(action, config)
    if (emit) params.onEmit(emit, at)
    if (!isDragging(store.get())) locked.current = false
  }

  useAutoScroll(params.scrollRef ?? idleScroll, pointerY, dragging && params.scrollRef !== null, params.topInset, () => {
    const last = lastPoint.current
    if (last) run({ type: 'move', point: { x: last.x, y: last.y, cell: cellAt(last.x, last.y) }, modifiers: { copy: last.copy } }, last)
  })
  useTouchLock(params.rootRef, locked)
  useHotkeys((event) => {
    if (event.key !== 'Escape') return
    event.preventDefault()
    run({ type: 'cancel' }, { x: 0, y: 0 })
  }, dragging)

  const finishPress = () => {
    cancelPress.current()
    cancelPress.current = () => undefined
  }

  return {
    store,
    handlers: {
      onPointerDown: (event) => {
        if (event.pointerType === 'mouse' && event.button !== 0) return
        const element = event.target instanceof Element ? event.target : null
        if (!element?.closest('[data-zone]')) return
        const target = targetOf(element, params)
        if (target === null) return
        const at = { x: event.clientX, y: event.clientY }
        pointerY.current = event.clientY
        lastPoint.current = { ...at, copy: false }
        if (target === 'readonly') {
          readonlyPress.current = element.closest('[data-occ]')?.getAttribute('data-occ') ?? null
          return
        }
        event.currentTarget.setPointerCapture(event.pointerId)
        const pointer = event.pointerType === 'touch' ? 'touch' : event.pointerType === 'pen' ? 'pen' : 'mouse'
        run({ type: 'down', target, point: pointOf(event), pointer }, at)
        if (pointer === 'touch') {
          finishPress()
          cancelPress.current = later(() => {
            locked.current = true
            run({ type: 'longPress' }, at)
          }, LONG_PRESS_MS)
        }
      },
      onPointerMove: (event) => {
        const state = store.get()
        if (state.kind === 'idle') return
        pointerY.current = event.clientY
        const copy = event.altKey || event.ctrlKey
        lastPoint.current = { x: event.clientX, y: event.clientY, copy }
        if (state.kind === 'pressed' && state.pointer === 'touch') finishPress()
        run({ type: 'move', point: pointOf(event), modifiers: { copy } }, { x: event.clientX, y: event.clientY })
      },
      onPointerUp: (event) => {
        finishPress()
        const at = { x: event.clientX, y: event.clientY }
        const press = readonlyPress.current
        readonlyPress.current = null
        if (press) {
          params.onEmit({ kind: 'click-event', id: press }, at)
          return
        }
        if (store.get().kind === 'idle') return
        run({ type: 'up', point: pointOf(event), modifiers: { copy: event.altKey || event.ctrlKey } }, at)
      },
      onPointerCancel: () => {
        finishPress()
        readonlyPress.current = null
        run({ type: 'cancel' }, { x: 0, y: 0 })
      },
    },
  }
}

export function intervalOf(state: ReturnType<MachineStore['get']>): Interval | null {
  return state.kind === 'creating' || state.kind === 'moving' || state.kind === 'resizing' ? state.preview : null
}
