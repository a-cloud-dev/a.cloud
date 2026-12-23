import { useRef, type PointerEvent } from 'react'
import { HEIGHT, snap, WIDTH, type Draft, type Linking, type Place, type View } from './types'
import { inGraph, zoomed } from './view'

const SLACK = 4

type Kind = 'pan' | 'node' | 'link'

type Held = { kind: Kind; id: string | null; start: Place; base: Place; moved: boolean; pointer: number }

type Props = {
  view: View
  setView: (view: View) => void
  places: ReadonlyMap<string, Place>
  setDraft: (draft: Draft | null) => void
  setLinking: (linking: Linking | null) => void
  onMove?: (id: string, place: Place) => void
  onConnect?: (from: string, to: string) => void
  onOpen?: (id: string) => void
  focus: (target: string) => void
}

const within = (event: PointerEvent<HTMLElement>): Place => {
  const box = event.currentTarget.closest('[data-slot="graph"]')?.getBoundingClientRect()
  return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) }
}

export function useGraphGestures({ view, setView, places, setDraft, setLinking, onMove, onConnect, onOpen, focus }: Props) {
  const held = useRef<Held | null>(null)
  const fingers = useRef(new Map<number, Place>())

  const under = (at: Place) => {
    const { x, y } = inGraph(view, at)
    return [...places].find(([, place]) => x >= place.x && x <= place.x + WIDTH && y >= place.y && y <= place.y + HEIGHT)?.[0]
  }

  const down = (event: PointerEvent<HTMLElement>, id: string | null, wanted: Kind) => {
    if (event.button !== 0) return
    event.stopPropagation()
    const at = within(event)
    fingers.current.set(event.pointerId, at)
    event.currentTarget.closest<HTMLElement>('[data-slot="graph"]')?.setPointerCapture(event.pointerId)
    const unpicked = event.pointerType === 'touch' && wanted === 'node' && !event.currentTarget.matches(':focus')
    const kind = unpicked || (wanted === 'node' && !onMove) ? 'pan' : wanted
    const base = kind === 'node' ? (places.get(id ?? '') ?? at) : { x: view.x, y: view.y }
    held.current = { kind, id, start: at, base, moved: false, pointer: event.pointerId }
  }

  const pinch = (pointer: number, at: Place) => {
    const [first, second] = [...fingers.current]
    if (!first || !second) return
    const other = first[0] === pointer ? second[1] : first[1]
    const before = fingers.current.get(pointer) ?? at
    const spread = Math.hypot(before.x - other.x, before.y - other.y)
    fingers.current.set(pointer, at)
    held.current = null
    if (spread > 0) setView(zoomed(view, { x: (at.x + other.x) / 2, y: (at.y + other.y) / 2 }, Math.hypot(at.x - other.x, at.y - other.y) / spread))
  }

  const placed = ({ base, start }: Held, at: Place): Place => ({ x: snap(base.x + (at.x - start.x) / view.k), y: snap(base.y + (at.y - start.y) / view.k) })

  const move = (event: PointerEvent<HTMLElement>) => {
    if (!fingers.current.has(event.pointerId)) return
    const at = within(event)
    if (fingers.current.size > 1) return pinch(event.pointerId, at)
    const gesture = held.current
    if (!gesture || gesture.pointer !== event.pointerId) return
    gesture.moved ||= Math.abs(at.x - gesture.start.x) > SLACK || Math.abs(at.y - gesture.start.y) > SLACK
    if (!gesture.moved) return
    if (gesture.kind === 'pan') setView({ ...view, x: gesture.base.x + at.x - gesture.start.x, y: gesture.base.y + at.y - gesture.start.y })
    else if (gesture.id === null) return
    else if (gesture.kind === 'node') setDraft({ id: gesture.id, ...placed(gesture, at) })
    else setLinking({ from: gesture.id, to: under(at) ?? gesture.id, at: inGraph(view, at) })
  }

  const up = (event: PointerEvent<HTMLElement>) => {
    fingers.current.delete(event.pointerId)
    const gesture = held.current
    held.current = null
    if (!gesture || gesture.pointer !== event.pointerId || gesture.id === null) return
    const at = within(event)
    if (gesture.kind === 'link') {
      setLinking(null)
      const target = under(at)
      if (gesture.moved && target !== undefined) onConnect?.(gesture.id, target)
    } else if (gesture.kind === 'node') {
      setDraft(null)
      const place = placed(gesture, at)
      if (!gesture.moved) onOpen?.(gesture.id)
      else if (place.x !== gesture.base.x || place.y !== gesture.base.y) onMove?.(gesture.id, place)
    } else if (!gesture.moved) {
      if (event.pointerType === 'touch') focus(`node:${gesture.id}`)
      else onOpen?.(gesture.id)
    }
  }

  const cancel = () => {
    held.current = null
    fingers.current.clear()
    setDraft(null)
    setLinking(null)
  }

  return { down, move, up, cancel }
}
