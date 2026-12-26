import type { KeyboardEvent } from 'react'
import { LEAP, STEP, type Draft, type GraphEdge, type GraphNode, type Linking, type Picked, type Place } from './types'
import type { Shape } from './shapes'
import { around, sideways, vertical } from '../keys'

const arrowOf = (key: string): Place | null => (vertical(key) === 0 && sideways(key) === 0 ? null : { x: sideways(key), y: vertical(key) })

type Props = {
  nodes: readonly GraphNode[]
  shapes: readonly Shape[]
  places: ReadonlyMap<string, Place>
  draft: Draft | null
  setDraft: (draft: Draft | null) => void
  linking: Linking | null
  setLinking: (linking: Linking | null) => void
  picked: Picked | null
  setPicked: (picked: Picked | null) => void
  focus: (target: string) => void
  onMove?: (id: string, place: Place) => void
  onConnect?: (from: string, to: string) => void
  onDisconnect?: (from: string, to: string) => void
  onOpen?: (id: string) => void
}

export const pickedFrom = (edge: GraphEdge & { key: string }, anchor: string): Picked => ({ key: edge.key, source: edge.source, target: edge.target, anchor })

export function useGraphKeys({ nodes, shapes, places, draft, setDraft, linking, setLinking, picked, setPicked, focus, onMove, onConnect, onDisconnect, onOpen }: Props) {
  const back = (id: string) => focus(`node:${id}`)

  const commit = () => {
    if (!draft) return
    const before = places.get(draft.id)
    setDraft(null)
    if (before?.x !== draft.x || before.y !== draft.y) onMove?.(draft.id, { x: draft.x, y: draft.y })
  }

  const link = (event: KeyboardEvent, from: string) => {
    if (!linking) return
    const arrow = arrowOf(event.key)
    if (arrow) {
      const at = nodes.findIndex((node) => node.id === linking.to)
      const next = nodes[around(at + arrow.x + arrow.y, nodes.length)]
      if (next) setLinking({ from, to: next.id })
    } else if (event.key === 'Enter') {
      setLinking(null)
      if (linking.to !== from) onConnect?.(from, linking.to)
    } else if (event.key === 'Escape') setLinking(null)
    else return
    event.preventDefault()
  }

  const of = (id: string) => shapes.filter((edge) => edge.source === id || edge.target === id).toSorted((a, b) => Number(b.source === id) - Number(a.source === id))

  const onNode = (event: KeyboardEvent, id: string) => {
    if (linking) return link(event, id)
    const arrow = arrowOf(event.key)
    const place = draft?.id === id ? draft : places.get(id)
    if (arrow && onMove && place) {
      const step = event.shiftKey ? LEAP : STEP
      setDraft({ id, x: place.x + arrow.x * step, y: place.y + arrow.y * step })
    } else if (event.key === 'Enter') {
      if (draft) commit()
      else onOpen?.(id)
    } else if (event.key === 'Escape' && draft) setDraft(null)
    else if (event.key === 'c' && onConnect) setLinking({ from: id, to: id })
    else if ((event.key === 'Delete' || event.key === 'Backspace') && onDisconnect) {
      const [first] = of(id)
      if (!first) return
      setPicked(pickedFrom(first, id))
      focus('unlink')
    } else return
    event.preventDefault()
  }

  const remove = () => {
    if (!picked) return
    setPicked(null)
    back(picked.anchor)
    onDisconnect?.(picked.source, picked.target)
  }

  const onPicked = (event: KeyboardEvent) => {
    if (!picked) return
    const arrow = arrowOf(event.key)
    if (arrow) {
      const all = of(picked.anchor)
      const next = all[around(all.findIndex((edge) => edge.key === picked.key) + arrow.x + arrow.y, all.length)]
      if (next) setPicked(pickedFrom(next, picked.anchor))
    } else if (event.key === 'Delete' || event.key === 'Backspace') remove()
    else if (event.key === 'Escape') {
      setPicked(null)
      back(picked.anchor)
    } else return
    event.preventDefault()
    event.stopPropagation()
  }

  return { onNode, onPicked, remove, commit }
}
