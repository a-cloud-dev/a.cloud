import { HEIGHT, WIDTH, type GraphEdge, type Place } from './types'

const BOW = 40
const APART = 52
const AROUND = 112
const BACK = 72
const HEAD = 7

export type Shape = GraphEdge & { key: string; path: string; head: string; middle: Place }

const centre = ({ x, y }: Place): Place => ({ x: x + WIDTH / 2, y: y + HEIGHT / 2 })

function rim(from: Place, towards: Place): Place {
  const dx = towards.x - from.x
  const dy = towards.y - from.y
  const share = Math.min(dx === 0 ? Infinity : WIDTH / 2 / Math.abs(dx), dy === 0 ? Infinity : HEIGHT / 2 / Math.abs(dy), 1)
  return { x: from.x + dx * share, y: from.y + dy * share }
}

const round = (value: number) => Math.round(value * 10) / 10

function arrow(from: Place, tip: Place): string {
  const length = Math.hypot(tip.x - from.x, tip.y - from.y) || 1
  const [ux, uy] = [(tip.x - from.x) / length, (tip.y - from.y) / length]
  const wing = (side: number) => `${round(tip.x - ux * HEAD - uy * side * HEAD * 0.6)},${round(tip.y - uy * HEAD + ux * side * HEAD * 0.6)}`
  return `M${wing(1)}L${round(tip.x)},${round(tip.y)}L${wing(-1)}`
}

export function bend(from: Place, to: Place, bow: number): { path: string; head: string; middle: Place } {
  const length = Math.hypot(to.x - from.x, to.y - from.y) || 1
  const control = { x: (from.x + to.x) / 2 - ((to.y - from.y) / length) * bow * 2, y: (from.y + to.y) / 2 + ((to.x - from.x) / length) * bow * 2 }
  const start = rim(from, control)
  const end = rim(to, control)
  return {
    path: `M${round(start.x)},${round(start.y)}Q${round(control.x)},${round(control.y)} ${round(end.x)},${round(end.y)}`,
    head: arrow(control, end),
    middle: { x: round((start.x + 2 * control.x + end.x) / 4), y: round((start.y + 2 * control.y + end.y) / 4) },
  }
}

function loop({ x, y }: Place, turn: number) {
  const left = x + WIDTH - 56 - turn * 24
  const rise = 40 + turn * 18
  const end = { x: left + 36, y }
  return { path: `M${left},${y}C${left - 8},${y - rise} ${left + 44},${y - rise} ${end.x},${end.y}`, head: arrow({ x: left + 44, y: y - rise }, end), middle: { x: left + 18, y: y - rise * 0.75 } }
}

export function shapes(edges: readonly GraphEdge[], places: ReadonlyMap<string, Place>): Shape[] {
  const pairs = new Map<string, number>()
  const directed = new Set(edges.map((edge) => JSON.stringify([edge.source, edge.target])))
  return edges.flatMap((edge) => {
    const from = places.get(edge.source)
    const to = places.get(edge.target)
    if (!from || !to) return []
    const pair = `${edge.source}>${edge.target}`
    const turn = pairs.get(pair) ?? 0
    pairs.set(pair, turn + 1)
    const key = turn === 0 ? pair : `${pair}>${turn}`
    if (edge.source === edge.target) return [{ ...edge, key, ...loop(from, turn) }]
    const answered = directed.has(JSON.stringify([edge.target, edge.source]))
    const upright = Math.abs(to.y - from.y) > Math.abs(to.x - from.x)
    const spans = Math.abs(to.x - from.x) > WIDTH * 2 || Math.abs(to.y - from.y) > HEIGHT * 4
    const backwards = upright ? to.y < from.y : to.x < from.x
    const around = upright ? AROUND + Math.abs(to.y - from.y) / 8 : BACK
    const bow = (spans && backwards ? around : answered ? (upright ? APART : BOW / 2) : 0) + turn * BOW
    return [{ ...edge, key, ...bend(centre(from), centre(to), bow) }]
  })
}
