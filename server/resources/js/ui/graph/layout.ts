import { HEIGHT, WIDTH, type GraphEdge, type GraphNode, type Place } from './types'

const ALONG = { across: 256, down: 112 }
const BESIDE = { across: 96, down: 192 }
const SWEEPS = 4

function forward(ids: readonly string[], out: ReadonlyMap<string, readonly string[]>): Map<string, string[]> {
  const kept = new Map<string, string[]>(ids.map((id) => [id, []]))
  const state = new Map<string, 'open' | 'done'>()
  const walk = (id: string) => {
    state.set(id, 'open')
    for (const next of out.get(id) ?? []) {
      if (state.get(next) === 'open') continue
      kept.get(id)?.push(next)
      if (!state.has(next)) walk(next)
    }
    state.set(id, 'done')
  }
  const entered = new Set([...out.values()].flat())
  for (const id of [...ids.filter((each) => !entered.has(each)), ...ids]) if (!state.has(id)) walk(id)
  return kept
}

function ranks(ids: readonly string[], out: ReadonlyMap<string, readonly string[]>): Map<string, number> {
  const waits = new Map(ids.map((id) => [id, 0]))
  for (const next of [...out.values()].flat()) waits.set(next, (waits.get(next) ?? 0) + 1)
  const rank = new Map(ids.map((id) => [id, 0]))
  const ready = ids.filter((id) => waits.get(id) === 0)
  for (let at = 0; at < ready.length; at++) {
    const id = ready[at] ?? ''
    for (const next of out.get(id) ?? []) {
      rank.set(next, Math.max(rank.get(next) ?? 0, (rank.get(id) ?? 0) + 1))
      waits.set(next, (waits.get(next) ?? 1) - 1)
      if (waits.get(next) === 0) ready.push(next)
    }
  }
  return rank
}

function ordered(columns: string[][], edges: readonly GraphEdge[]): string[][] {
  const near = new Map<string, string[]>()
  for (const { source, target } of edges) {
    near.set(source, [...(near.get(source) ?? []), target])
    near.set(target, [...(near.get(target) ?? []), source])
  }
  let held = columns
  for (let sweep = 0; sweep < SWEEPS; sweep++) {
    const at = new Map(held.flatMap((column) => column.map((id, row) => [id, row - (column.length - 1) / 2] as const)))
    const weight = (id: string) => {
      const around = near.get(id) ?? []
      return around.length === 0 ? (at.get(id) ?? 0) : around.reduce((sum, other) => sum + (at.get(other) ?? 0), 0) / around.length
    }
    held = held.map((column) => column.toSorted((a, b) => weight(a) - weight(b)))
  }
  return held
}

const covers = (a: Place, b: Place) => Math.abs(a.x - b.x) < WIDTH && Math.abs(a.y - b.y) < HEIGHT

export function layout(nodes: readonly GraphNode[], edges: readonly GraphEdge[], vertical: boolean): ReadonlyMap<string, Place> {
  const ids = nodes.map((node) => node.id)
  const known = new Set(ids)
  const inner = edges.filter((edge) => edge.source !== edge.target && known.has(edge.source) && known.has(edge.target))
  const out = new Map(ids.map((id) => [id, inner.filter((edge) => edge.source === id).map((edge) => edge.target)]))
  const tree = forward(ids, out)
  const rank = ranks(ids, tree)
  const columns: string[][] = []
  for (const id of ids) (columns[rank.get(id) ?? 0] ??= []).push(id)
  const key = vertical ? 'down' : 'across'
  const found = new Map(
    ordered(columns, inner).flatMap((column, along) =>
      column.map((id, row) => {
        const beside = (row - (column.length - 1) / 2) * BESIDE[key]
        const forwards = along * ALONG[key]
        return [id, vertical ? { x: beside, y: forwards } : { x: forwards, y: beside }] as const
      }),
    ),
  )
  const places = new Map(nodes.flatMap((node) => (node.x === undefined || node.y === undefined ? [] : [[node.id, { x: node.x, y: node.y }] as const])))
  for (const id of ids) {
    if (places.has(id)) continue
    let place = found.get(id) ?? { x: 0, y: 0 }
    while ([...places.values()].some((other) => covers(place, other))) place = vertical ? { x: place.x + BESIDE.down, y: place.y } : { x: place.x, y: place.y + BESIDE.across }
    places.set(id, place)
  }
  return places
}
