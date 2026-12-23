const INTERVALS = 5
const NICE = [1, 2, 5, 10]

export type Values = readonly (number | null)[]
export type Domain = { min: number; max: number }
export type Span = readonly [from: number, to: number]

export function ticksFor({ min, max }: Domain): number[] {
  if (max === min) return [min, min + 1]
  const raw = (max - min) / INTERVALS
  const power = 10 ** Math.floor(Math.log10(raw))
  const step = (NICE.find((each) => each * power >= raw) ?? 10) * power
  const first = Math.floor(min / step)
  const last = Math.max(Math.ceil(max / step), first + 1)
  return Array.from({ length: last - first + 1 }, (_, at) => Number(((first + at) * step).toPrecision(12)))
}

export function stacked(series: readonly Values[]): Span[][] {
  const above: number[] = []
  const below: number[] = []
  return series.map((values) =>
    values.map((value, at) => {
      const side = (value ?? 0) < 0 ? below : above
      const from = side[at] ?? 0
      side[at] = from + (value ?? 0)
      return [from, side[at]] as const
    }),
  )
}

export function domainOf(series: readonly Values[], stack: boolean, lines: readonly Values[], levels: readonly number[]): Domain {
  const drawn = stack ? stacked(series).flat(2) : series.flat()
  let min = 0
  let max = 0
  for (const value of [drawn, lines.flat(), levels].flat()) {
    if (value === null) continue
    min = Math.min(min, value)
    max = Math.max(max, value)
  }
  return { min, max }
}

type Across = { count: number; days?: readonly number[]; banded: boolean; width: number; inset: number }

export function xPositions({ count, days, banded, width, inset }: Across): number[] {
  if (banded) return Array.from({ length: count }, (_, at) => ((at + 0.5) * width) / count)
  if (count === 1) return [width / 2]
  const places = days ?? Array.from({ length: count }, (_, at) => at)
  const first = Math.min(...places)
  const range = Math.max(...places) - first
  return places.map((place) => (range === 0 ? width / 2 : inset + ((place - first) / range) * (width - 2 * inset)))
}

export const labelStep = (count: number, width: number, labelWidth: number): number => Math.max(1, Math.ceil((count * labelWidth) / Math.max(width, 1)))

export function nearest(positions: readonly number[], at: number): number {
  let best = 0
  positions.forEach((position, index) => {
    if (Math.abs(position - at) < Math.abs((positions[best] ?? 0) - at)) best = index
  })
  return best
}

const DAY_STEPS = [1, 2, 3, 5, 7, 14, 28, 56, 91, 182, 364]

export function dayTicks(first: number, last: number, width: number, labelWidth: number): number[] {
  const room = width / Math.max(last - first, 1)
  const step = DAY_STEPS.find((each) => each * room >= labelWidth) ?? Math.ceil(labelWidth / room / 364) * 364
  return Array.from({ length: Math.floor((last - first) / step) + 1 }, (_, at) => first + at * step)
}
