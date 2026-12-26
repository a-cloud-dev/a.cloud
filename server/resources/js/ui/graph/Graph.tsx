import { Maximize2Icon, MinusIcon, PlusIcon, SquarePlusIcon, Trash2Icon } from 'lucide-react'
import { useT } from '@/i18n'
import { useId, useReducer, type PointerEvent } from 'react'
import { IconButton } from '../Button'
import { Empty } from '../Empty'
import { useGraphCanvas } from './useGraphCanvas'
import { useFocusRequest } from '../hooks/useFocusRequest'
import { bend, shapes, type Shape } from './shapes'
import { Edges } from './Edges'
import { layout } from './layout'
import { Node } from './Node'
import { HEIGHT, snap, WIDTH, type Draft, type GraphProps, type Linking, type Picked, type Place, type View } from './types'
import { useGraphGestures } from './useGraphGestures'
import { pickedFrom, useGraphKeys } from './useGraphKeys'
import { fitted, tallness, inGraph, revealed, zoomed } from './view'

const NARROW = 600
const FACTOR = 1.25

type State = { view: View | null; draft: Draft | null; linking: Linking | null; picked: Picked | null; request: string | null }

const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

const FRESH: State = { view: null, draft: null, linking: null, picked: null, request: null }

export function Graph({ label, nodes, edges, empty, onMove, onConnect, onDisconnect, onOpen, onAdd }: GraphProps) {
  const t = useT()
  const [{ view, draft, linking, picked, request }, patch] = useReducer(merge, FRESH)
  const helpId = useId()
  const { ref, size } = useGraphCanvas({
    needsView: view === null && nodes.length > 0,
    fit: (measured) => patch({ view: fitted(places.values(), measured) }),
    zoom: (at, factor) => patch({ view: zoomed(shown, at, factor) }),
  })
  const places = layout(nodes, edges, size.width > 0 && size.width < NARROW)
  const shown = view ?? fitted(places.values(), size)
  const at = draft ? new Map(places).set(draft.id, { x: draft.x, y: draft.y }) : places
  const drawn = shapes(edges, at)
  const titles = new Map(nodes.map((node) => [node.id, node.label]))
  const title = (id: string) => titles.get(id) ?? ''
  const out = (id: string) => edges.filter((edge) => edge.source === id).map((edge) => (edge.label ? t('plugin.graph.moves', { label: edge.label, to: title(edge.target) }) : t('plugin.graph.to', { to: title(edge.target) })))
  const middle = { x: size.width / 2, y: size.height / 2 }
  const setView = (next: View) => patch({ view: next })
  const setDraft = (next: Draft | null) => patch({ draft: next })
  const setLinking = (next: Linking | null) => patch({ linking: next })
  const setPicked = (next: Picked | null) => patch({ picked: next })
  const focus = (target: string) => patch({ request: target })

  const gestures = useGraphGestures({ view: shown, setView, places, setDraft, setLinking, onMove, onConnect, onOpen, focus })
  const keys = useGraphKeys({ nodes, shapes: drawn, places, draft, setDraft, linking, setLinking, picked, setPicked, focus, onMove, onConnect, onDisconnect, onOpen })
  useFocusRequest(ref, request, () => patch({ request: null }))

  const add = (centre: Place) => onAdd?.({ x: snap(centre.x - WIDTH / 2), y: snap(centre.y - HEIGHT / 2) })
  const pick = (shape: Shape, event: PointerEvent) => {
    event.stopPropagation()
    event.preventDefault()
    setPicked(pickedFrom(shape, shape.source))
    focus('unlink')
  }
  const from = linking ? at.get(linking.from) : undefined
  const to = linking ? (linking.from === linking.to ? linking.at : at.get(linking.to)) : undefined
  const loose = from && to ? bend({ x: from.x + WIDTH / 2, y: from.y + HEIGHT / 2 }, linking?.from === linking?.to ? to : { x: to.x + WIDTH / 2, y: to.y + HEIGHT / 2 }, 0) : null
  const held = picked ? drawn.find((shape) => shape.key === picked.key) : undefined
  const saying = linking && !linking.at ? t('plugin.graph.linking', { from: title(linking.from), to: title(linking.to) }) : draft ? `${title(draft.id)}: ${draft.x}, ${draft.y}` : ''

  return (
    <div className="min-w-0">
      {nodes.length === 0 ? <Empty layout="note" title={empty ?? label} /> : null}
      <div
        ref={ref}
        data-slot="graph"
        role="group"
        aria-label={label}
        tabIndex={0}
        className="relative cursor-grab touch-none overflow-hidden rounded-md border border-border bg-background outline-none select-none focus-visible:ring-2 focus-visible:ring-ring active:cursor-grabbing"
        style={{ height: tallness(places.values()) }}
        onPointerDown={(event) => gestures.down(event, null, 'pan')}
        onPointerMove={gestures.move}
        onPointerUp={gestures.up}
        onPointerCancel={gestures.cancel}
        onDoubleClick={(event) => {
          if (event.target !== event.currentTarget) return
          const box = event.currentTarget.getBoundingClientRect()
          add(inGraph(shown, { x: event.clientX - box.left, y: event.clientY - box.top }))
        }}
        onKeyDown={(event) => {
          const factor = event.key === '+' || event.key === '=' ? FACTOR : event.key === '-' ? 1 / FACTOR : null
          if (factor !== null) setView(zoomed(shown, middle, factor))
          else if (event.key === '0') setView(fitted(at.values(), size))
          else if (event.target === event.currentTarget && event.key.startsWith('Arrow'))
            setView({ ...shown, x: shown.x + (event.key === 'ArrowLeft' ? 48 : event.key === 'ArrowRight' ? -48 : 0), y: shown.y + (event.key === 'ArrowUp' ? 48 : event.key === 'ArrowDown' ? -48 : 0) })
          else return
          event.preventDefault()
        }}
      >
        <div data-slot="graph-world" className="absolute top-0 left-0 origin-top-left" style={{ transform: `translate(${shown.x}px, ${shown.y}px) scale(${shown.k})` }}>
          <Edges shapes={drawn} picked={picked?.key ?? null} loose={loose} onPick={onDisconnect ? pick : undefined} />
          {nodes.map((node) => (
            <Node
              key={node.id}
              node={node}
              place={at.get(node.id) ?? { x: 0, y: 0 }}
              description={[node.label, ...out(node.id)].join(', ')}
              describedBy={helpId}
              lifted={draft?.id === node.id}
              targeted={linking?.to === node.id && linking.from !== node.id}
              movable={onMove !== undefined}
              linkable={onConnect !== undefined}
              opens={onOpen !== undefined}
              onDown={(event, kind) => gestures.down(event, node.id, kind)}
              onKey={(event) => keys.onNode(event, node.id)}
              onFocus={() => {
                const place = at.get(node.id)
                if (place) setView(revealed(shown, place, size))
              }}
              onBlur={keys.commit}
              onOpen={() => onOpen?.(node.id)}
            />
          ))}
        </div>
        {picked && held ? (
          <span className="absolute -translate-x-1/2 -translate-y-1/2 rounded-full border border-border bg-background shadow-md" style={{ left: shown.x + held.middle.x * shown.k, top: shown.y + held.middle.y * shown.k - (held.label ? 24 : 0) }} onPointerDown={(event) => event.stopPropagation()}>
            <IconButton
              small
              tip={false}
              icon={Trash2Icon}
              label={t('plugin.graph.unlink', { from: title(picked.source), to: title(picked.target) })}
              data-focus="unlink"
              onClick={keys.remove}
              onKeyDown={keys.onPicked}
              onBlur={() => {
                if (request !== 'unlink') setPicked(null)
              }}
            />
          </span>
        ) : null}
        <div className="absolute right-2 bottom-2 flex cursor-default gap-0.5 rounded-md border border-border bg-background p-0.5 shadow-xs" onPointerDown={(event) => event.stopPropagation()}>
          {onAdd ? <IconButton small icon={SquarePlusIcon} label={t('plugin.graph.add')} onClick={() => add(inGraph(shown, middle))} /> : null}
          <IconButton small icon={MinusIcon} label={t('plugin.graph.zoomOut')} onClick={() => setView(zoomed(shown, middle, 1 / FACTOR))} />
          <IconButton small icon={PlusIcon} label={t('plugin.graph.zoomIn')} onClick={() => setView(zoomed(shown, middle, FACTOR))} />
          <IconButton small icon={Maximize2Icon} label={t('plugin.graph.fit')} onClick={() => setView(fitted(at.values(), size))} />
        </div>
      </div>
      <p id={helpId} className="sr-only">
        {t('plugin.graph.help')}
      </p>
      <ul aria-label={label} className="sr-only">
        {nodes.map((node) => (
          <li key={node.id}>{`${node.label}: ${out(node.id).join(', ') || t('plugin.graph.none')}`}</li>
        ))}
      </ul>
      <span aria-live="polite" className="sr-only">
        {saying}
      </span>
    </div>
  )
}
