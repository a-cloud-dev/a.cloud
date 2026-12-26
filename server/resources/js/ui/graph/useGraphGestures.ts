import { useRef, type PointerEvent } from 'react'
import { usePointerDrag, type Grip } from '../drag'
import { HEIGHT, snap, WIDTH, type Draft, type Linking, type Place, type View } from './types'
import { inGraph, zoomed } from './view'

type Kind = 'pan' | 'node' | 'link'

type Held = { kind: Kind; id: string | null; base: Place }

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

export function useGraphGestures({ view, setView, places, setDraft, setLinking, onMove, onConnect, onOpen, focus }: Props) {
  const fingers = useRef(new Map<number, Place>())

  const under = (at: Place) => {
    const { x, y } = inGraph(view, at)
    return [...places].find(([, place]) => x >= place.x && x <= place.x + WIDTH && y >= place.y && y <= place.y + HEIGHT)?.[0]
  }

  const placed = ({ what, start, at }: Grip<Held>): Place => ({ x: snap(what.base.x + (at.x - start.x) / view.k), y: snap(what.base.y + (at.y - start.y) / view.k) })

  const drag = usePointerDrag<Held>({
    inside: '[data-slot="graph"]',
    onDrag: (grip) => {
      const { what, start, at } = grip
      if (what.kind === 'pan') setView({ ...view, x: what.base.x + at.x - start.x, y: what.base.y + at.y - start.y })
      else if (what.id === null) return
      else if (what.kind === 'node') setDraft({ id: what.id, ...placed(grip) })
      else setLinking({ from: what.id, to: under(at) ?? what.id, at: inGraph(view, at) })
    },
    onDrop: (grip) => {
      const { what, at, moved, event } = grip
      if (what.id === null) return
      if (what.kind === 'link') {
        setLinking(null)
        const target = under(at)
        if (moved && target !== undefined) onConnect?.(what.id, target)
      } else if (what.kind === 'node') {
        setDraft(null)
        const place = placed(grip)
        if (!moved) onOpen?.(what.id)
        else if (place.x !== what.base.x || place.y !== what.base.y) onMove?.(what.id, place)
      } else if (!moved) {
        if (event.pointerType === 'touch') focus(`node:${what.id}`)
        else onOpen?.(what.id)
      }
    },
    onCancel: () => {
      setDraft(null)
      setLinking(null)
    },
  })

  const down = (event: PointerEvent<HTMLElement>, id: string | null, wanted: Kind) => {
    if (event.button !== 0) return
    event.stopPropagation()
    const at = drag.within(event)
    fingers.current.set(event.pointerId, at)
    event.currentTarget.closest<HTMLElement>('[data-slot="graph"]')?.setPointerCapture(event.pointerId)
    const unpicked = event.pointerType === 'touch' && wanted === 'node' && !event.currentTarget.matches(':focus')
    const kind = unpicked || (wanted === 'node' && !onMove) ? 'pan' : wanted
    drag.down(event, { kind, id, base: kind === 'node' ? (places.get(id ?? '') ?? at) : { x: view.x, y: view.y } })
  }

  const pinch = (pointer: number, at: Place) => {
    const [first, second] = [...fingers.current]
    if (!first || !second) return
    const other = first[0] === pointer ? second[1] : first[1]
    const before = fingers.current.get(pointer) ?? at
    const spread = Math.hypot(before.x - other.x, before.y - other.y)
    fingers.current.set(pointer, at)
    drag.cancel()
    if (spread > 0) setView(zoomed(view, { x: (at.x + other.x) / 2, y: (at.y + other.y) / 2 }, Math.hypot(at.x - other.x, at.y - other.y) / spread))
  }

  const move = (event: PointerEvent<HTMLElement>) => {
    if (fingers.current.size > 1 && fingers.current.has(event.pointerId)) pinch(event.pointerId, drag.within(event))
    else drag.move(event)
  }

  const up = (event: PointerEvent<HTMLElement>) => {
    fingers.current.delete(event.pointerId)
    drag.up(event)
  }

  const cancel = () => {
    fingers.current.clear()
    drag.cancel()
  }

  return { down, move, up, cancel }
}
