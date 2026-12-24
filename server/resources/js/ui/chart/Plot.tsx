import { useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from 'react'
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
const INSET = 24

type Props = ChartProps & { width: number; shown: readonly DrawnSeries[] }

export function Plot({ width, shown, label, kind, curve, stacked = false, x, target, average, format, onPress }: Props) {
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
  const [picked, pick] = useState<string>()
  const held = cursor === null ? [] : shown.filter((each) => (each.values[cursor] ?? null) !== null)
  const chosen = held.find((each) => each.id === picked)

  const keys = (event: KeyboardEvent) => {
    const turn = { ArrowUp: -1, ArrowDown: 1 }[event.key]
    const current = chosen ?? held[0]
    if (turn !== undefined && current) {
      pick(held[(held.indexOf(current) + turn + held.length) % held.length]?.id)
    } else if ((event.key === 'Enter' || event.key === ' ') && onPress && current && cursor !== null) {
      onPress({ series: current.id, at: cursor })
    } else return key(event)
    event.preventDefault()
  }

  const press = (event: MouseEvent<SVGSVGElement>) => {
    const mark = event.target instanceof Element ? event.target.closest('[data-at]') : null
    const series = mark?.closest('[data-series]')?.getAttribute('data-series')
    if (series) return onPress?.({ series, at: Number(mark?.getAttribute('data-at')) })
    if (cursor === null || (kind !== 'line' && kind !== 'area')) return
    const down = event.clientY - event.currentTarget.getBoundingClientRect().top - TOP
    const [near] = held.map((each) => ({ id: each.id, far: Math.abs(frame.y(each.values[cursor] ?? 0) - down) })).sort((a, b) => a.far - b.far)
    if (near) onPress?.({ series: near.id, at: cursor })
  }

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
    const rows = (chosen ? [chosen] : [...shown, ...(target ? [{ ...target, id: 'target' }] : [])]).flatMap((each) => {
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
        className="block touch-pan-y rounded-md outline-none select-none focus-visible:ring-2 focus-visible:ring-ring/60 data-pressable:cursor-pointer"
        data-pressable={onPress ? true : undefined}
        onPointerMove={hover}
        onPointerDown={hover}
        onPointerLeave={(event) => {
          if (event.pointerType === 'mouse') point(null)
        }}
        onBlur={() => point(null)}
        onKeyDown={keys}
        onClick={onPress ? press : undefined}
      >
        <g transform={`translate(${gutter},${TOP})`}>
          <Axes frame={frame} x={x} ticks={ticks} banded={banded} format={format} />
          {cursor !== null && banded ? <Cursor at={cursor} kind={kind} stacked={stack} series={shown} frame={frame} /> : null}
          <Guides frame={frame} target={banded ? undefined : target} average={average} />
          <Marks kind={kind} stacked={stack} step={curve === 'step'} series={shown} frame={frame} />
          {banded ? <Guides frame={frame} target={target} /> : null}
          {cursor !== null && !banded ? <Cursor at={cursor} kind={kind} stacked={stack} series={shown} frame={frame} /> : null}
        </g>
      </svg>
      {cursor !== null ? (
        <Tip at={cursor} left={gutter + (frame.xs[cursor] ?? 0)} flipped={(frame.xs[cursor] ?? 0) > inner / 2} x={x} kind={kind} series={shown} target={target} format={format} chosen={chosen?.id} />
      ) : null}
      <span aria-live="polite" className="sr-only">
        {said()}
      </span>
    </div>
  )
}
