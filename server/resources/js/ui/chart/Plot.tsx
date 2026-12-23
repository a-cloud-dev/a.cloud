import type { PointerEvent } from 'react'
import { Axes, gutterFor } from './Axes'
import { Cursor } from './Cursor'
import { Guides } from './Guides'
import { Marks } from './Marks'
import { domainOf, nearest, ticksFor, xPositions } from './scale'
import { Tip } from './Tip'
import type { ChartProps, DrawnSeries, Frame } from './types'
import { useCursor } from './useCursor'

export const PLOT_HEIGHT = 240
const TOP = 10
const RIGHT = 8
const BOTTOM = 28
const INSET = 18

type Props = ChartProps & { width: number; shown: readonly DrawnSeries[] }

export function Plot({ width, shown, label, kind, stacked = false, x, target, average, format }: Props) {
  const banded = kind === 'bar'
  const stack = stacked && (banded || kind === 'area')
  const values = shown.map((each) => each.values)
  const ticks = ticksFor(domainOf(values, stack, target ? [target.values] : [], average ? [average.value] : []))
  const [low = 0, high = 1] = [ticks[0], ticks[ticks.length - 1]]
  const gutter = gutterFor(ticks, format)
  const inner = Math.max(width - gutter - RIGHT, 1)
  const height = PLOT_HEIGHT - TOP - BOTTOM
  const frame: Frame = {
    width: inner,
    height,
    xs: xPositions({ count: x.labels.length, days: x.days, banded, width: inner, inset: INSET }),
    y: (value) => height - ((value - low) / (high - low)) * height,
  }
  const { cursor, point, key } = useCursor(x.labels.length)

  const hover = (event: PointerEvent<SVGSVGElement>) => {
    const box = event.currentTarget.getBoundingClientRect()
    const across = event.clientX - box.left - gutter
    if (kind !== 'points') return point(nearest(frame.xs, across))
    const down = event.clientY - box.top - TOP
    const far = frame.xs.map((at, index) => Math.min(...shown.map(({ values: held }) => Math.hypot(at - across, held[index] == null ? Infinity : frame.y(held[index]) - down))))
    point(far.indexOf(Math.min(...far)))
  }

  const said = () => {
    if (cursor === null) return ''
    const rows = [...shown, ...(target ? [{ ...target, id: 'target' }] : [])].flatMap((each) => {
      const value = each.values[cursor] ?? null
      return value === null ? [] : [`${each.label} ${format(value)}`]
    })
    return `${[x.labels[cursor], x.notes?.[cursor]].filter(Boolean).join(' · ')}: ${rows.join(', ')}`
  }

  return (
    <div className="relative">
      <svg
        data-slot="chart-plot"
        role="application"
        aria-label={label}
        tabIndex={0}
        width={width}
        height={PLOT_HEIGHT}
        className="block touch-pan-y rounded-md outline-none select-none focus-visible:ring-2 focus-visible:ring-ring/60"
        onPointerMove={hover}
        onPointerDown={hover}
        onPointerLeave={(event) => {
          if (event.pointerType === 'mouse') point(null)
        }}
        onBlur={() => point(null)}
        onKeyDown={key}
      >
        <g transform={`translate(${gutter},${TOP})`}>
          <Axes frame={frame} x={x} ticks={ticks} banded={banded} format={format} />
          {cursor !== null && banded ? <Cursor at={cursor} kind={kind} stacked={stack} series={shown} frame={frame} /> : null}
          <Guides frame={frame} target={banded ? undefined : target} average={average} />
          <Marks kind={kind} stacked={stack} series={shown} frame={frame} />
          {banded ? <Guides frame={frame} target={target} /> : null}
          {cursor !== null && !banded ? <Cursor at={cursor} kind={kind} stacked={stack} series={shown} frame={frame} /> : null}
        </g>
      </svg>
      {cursor !== null ? (
        <Tip at={cursor} left={gutter + (frame.xs[cursor] ?? 0)} flipped={(frame.xs[cursor] ?? 0) > inner / 2} x={x} kind={kind} series={shown} target={target} format={format} />
      ) : null}
      <span aria-live="polite" className="sr-only">
        {said()}
      </span>
    </div>
  )
}
