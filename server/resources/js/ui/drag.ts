import { useEffect, useRef, type PointerEvent, type RefObject } from 'react'
import { later } from './timers'

const HOLD = 400
const SLIP = 8
const SLACK = 4
const TYPED = 'input, textarea, select, [contenteditable="true"]'

export const HELD_BY_FINGER = 'pointer-coarse:select-none [-webkit-touch-callout:none]'

type Spot = { x: number; y: number }
type Finger = Spot & { source: HTMLElement; data: DataTransfer | null; over: Element | null; taken: boolean; stop: () => void }

function carriedBy(root: HTMLElement): () => void {
  let finger: Finger | null = null
  let telling = false
  const tell = (now: Finger, kind: string, to: Element | null, related: Element | null = null): boolean => {
    telling = true
    const answered = to?.dispatchEvent(new DragEvent(kind, { bubbles: true, cancelable: true, dataTransfer: now.data, relatedTarget: related, clientX: now.x, clientY: now.y })) ?? true
    telling = false
    return !answered
  }
  const lift = (now: Finger) => {
    now.data = new DataTransfer()
    if (tell(now, 'dragstart', now.source)) finger = null
    else now.source.dataset.carried = ''
  }
  const release = () => {
    const now = finger
    finger?.stop()
    finger = null
    if (!now?.data) return null
    delete now.source.dataset.carried
    return now
  }
  const start = (event: TouchEvent) => {
    leave()
    const [touch, second] = event.touches
    const source = event.target instanceof Element && !event.target.closest(TYPED) ? event.target.closest<HTMLElement>('[draggable="true"]') : null
    if (!touch || second || !source || !root.contains(source)) return
    const next: Finger = { x: touch.clientX, y: touch.clientY, source, data: null, over: null, taken: false, stop: () => undefined }
    next.stop = later(() => lift(next), HOLD)
    finger = next
  }
  const move = (event: TouchEvent) => {
    const [touch] = event.touches
    if (!finger || !touch) return
    if (!finger.data) {
      if (Math.hypot(touch.clientX - finger.x, touch.clientY - finger.y) > SLIP) release()
      return
    }
    event.preventDefault()
    const before = finger.over
    Object.assign(finger, { x: touch.clientX, y: touch.clientY, over: document.elementFromPoint(touch.clientX, touch.clientY) })
    if (finger.over !== before) {
      tell(finger, 'dragenter', finger.over, before)
      tell(finger, 'dragleave', before, finger.over)
    }
    finger.taken = tell(finger, 'dragover', finger.over)
  }
  const drop = (event: TouchEvent) => {
    const now = release()
    if (!now) return
    event.preventDefault()
    tell(now, now.taken ? 'drop' : 'dragleave', now.over)
    tell(now, 'dragend', now.source)
  }
  const leave = () => {
    const now = release()
    if (!now) return
    tell(now, 'dragleave', now.over)
    tell(now, 'dragend', now.source)
  }
  const only = (event: Event) => {
    if (!finger || telling) return
    event.preventDefault()
    event.stopPropagation()
  }
  root.addEventListener('touchstart', start, { passive: true })
  root.addEventListener('touchmove', move, { passive: false })
  root.addEventListener('touchend', drop)
  root.addEventListener('touchcancel', leave)
  root.addEventListener('dragstart', only, true)
  root.addEventListener('contextmenu', only, true)
  return () => {
    release()
    root.removeEventListener('touchstart', start)
    root.removeEventListener('touchmove', move)
    root.removeEventListener('touchend', drop)
    root.removeEventListener('touchcancel', leave)
    root.removeEventListener('dragstart', only, true)
    root.removeEventListener('contextmenu', only, true)
  }
}

export function useFingerDrag(holder: RefObject<HTMLElement | null>): void {
  useEffect(() => (holder.current ? carriedBy(holder.current) : undefined), [holder])
}

type Press = PointerEvent<HTMLElement>
type Held<T> = { what: T; start: Spot; moved: boolean; pointer: number }
export type Grip<T> = { what: T; start: Spot; at: Spot; moved: boolean; event: Press }

type Drag<T> = { inside: string; onDrag: (grip: Grip<T>) => void; onDrop: (grip: Grip<T>) => void; onCancel: () => void }

export function usePointerDrag<T>({ inside, onDrag, onDrop, onCancel }: Drag<T>) {
  const held = useRef<Held<T> | null>(null)
  const within = (event: Press): Spot => {
    const box = event.currentTarget.closest(inside)?.getBoundingClientRect()
    return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) }
  }
  const own = (event: Press): Grip<T> | null => (held.current?.pointer === event.pointerId ? { ...held.current, at: within(event), event } : null)
  const cancel = () => {
    held.current = null
    onCancel()
  }
  return {
    within,
    cancel,
    down: (event: Press, what: T) => {
      held.current = { what, start: within(event), moved: false, pointer: event.pointerId }
    },
    move: (event: Press) => {
      const grip = own(event)
      if (!grip || !held.current) return
      if (event.buttons === 0) return cancel()
      grip.moved ||= Math.abs(grip.at.x - grip.start.x) > SLACK || Math.abs(grip.at.y - grip.start.y) > SLACK
      held.current.moved = grip.moved
      if (grip.moved) onDrag(grip)
    },
    up: (event: Press) => {
      const grip = own(event)
      held.current = null
      if (grip) onDrop(grip)
    },
  }
}
