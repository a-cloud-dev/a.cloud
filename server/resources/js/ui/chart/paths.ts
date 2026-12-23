import type { Span, Values } from './scale'
import type { Frame } from './types'

const point = (x: number, y: number) => `${Math.round(x * 10) / 10},${Math.round(y * 10) / 10}`

export function linePath(values: Values, frame: Frame): string {
  let drawing = false
  let path = ''
  for (let at = 0; at < frame.xs.length; at += 1) {
    const value = values[at] ?? null
    if (value === null) {
      drawing = false
      continue
    }
    const next = point(frame.xs[at] ?? 0, frame.y(value))
    const alone = !drawing && (values[at + 1] ?? null) === null
    path += `${drawing ? 'L' : 'M'}${next}${alone ? 'h0.01' : ''}`
    drawing = true
  }
  return path
}

export function areaPath(spans: readonly Span[], frame: Frame): string {
  if (spans.length === 0) return ''
  const edge = (side: 0 | 1) => spans.map((span, at) => point(frame.xs[at] ?? 0, frame.y(span[side])))
  return `M${edge(1).join('L')}L${edge(0).reverse().join('L')}Z`
}

export function barPath(left: number, width: number, from: number, to: number, round: number): string {
  const up = to < from
  const radius = Math.min(round, width / 2, Math.abs(from - to))
  const turn = up ? radius : -radius
  return `M${point(left, from)}V${to + turn}Q${point(left, to)} ${point(left + radius, to)}H${left + width - radius}Q${point(left + width, to)} ${point(left + width, to + turn)}V${from}Z`
}
