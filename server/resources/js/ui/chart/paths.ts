import type { Span, Values } from './scale'
import type { Frame } from './types'

const round = (value: number) => Math.round(value * 10) / 10
const point = (x: number, y: number) => `${round(x)},${round(y)}`

export function linePath(values: Values, frame: Frame, step = false): string {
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
    path += drawing && step ? `H${round(frame.xs[at] ?? 0)}V${round(frame.y(value))}` : `${drawing ? 'L' : 'M'}${next}${alone ? 'h0.01' : ''}`
    drawing = true
  }
  return path
}

export function areaPath(spans: readonly Span[], frame: Frame, step = false): string {
  if (spans.length === 0) return ''
  const edge = (side: 0 | 1) =>
    spans.flatMap((span, at) => {
      const here = point(frame.xs[at] ?? 0, frame.y(span[side]))
      return step && at > 0 ? [point(frame.xs[at] ?? 0, frame.y(spans[at - 1]?.[side] ?? 0)), here] : [here]
    })
  return `M${edge(1).join('L')}L${edge(0).reverse().join('L')}Z`
}

export function barPath(left: number, width: number, from: number, to: number, round: number): string {
  const up = to < from
  const radius = Math.min(round, width / 2, Math.abs(from - to))
  const turn = up ? radius : -radius
  return `M${point(left, from)}V${to + turn}Q${point(left, to)} ${point(left + radius, to)}H${left + width - radius}Q${point(left + width, to)} ${point(left + width, to + turn)}V${from}Z`
}
