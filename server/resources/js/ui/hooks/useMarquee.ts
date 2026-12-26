import { useState, type PointerEvent } from 'react'

type Point = { x: number; y: number }
type MarqueeBox = { from: Point; to: Point }

const MIN_DRAG = 4

type Options = { onChange: (box: MarqueeBox) => void; onEnd: () => void; onClear: () => void }

function contentPoint(event: PointerEvent<HTMLElement>): Point {
  const bounds = event.currentTarget.getBoundingClientRect()
  return {
    x: event.clientX - bounds.left + event.currentTarget.scrollLeft,
    y: event.clientY - bounds.top + event.currentTarget.scrollTop,
  }
}

export function useMarquee({ onChange, onEnd, onClear }: Options) {
  const [box, setBox] = useState<MarqueeBox | null>(null)
  return {
    box,
    handlers: {
      onPointerDown: (event: PointerEvent<HTMLElement>) => {
        if (event.button !== 0 || event.pointerType === 'touch') return
        if (!(event.target instanceof Element) || !event.currentTarget.contains(event.target)) return
        if (event.target.closest('[data-entry],button,a,input,[role=button],[role=columnheader]')) return
        event.currentTarget.setPointerCapture(event.pointerId)
        const point = contentPoint(event)
        setBox({ from: point, to: point })
      },
      onPointerMove: (event: PointerEvent<HTMLElement>) => {
        if (!box) return
        const next = { from: box.from, to: contentPoint(event) }
        setBox(next)
        if (Math.abs(next.to.x - next.from.x) > MIN_DRAG || Math.abs(next.to.y - next.from.y) > MIN_DRAG) onChange(next)
      },
      onPointerUp: (event: PointerEvent<HTMLElement>) => {
        if (!box) return
        event.currentTarget.releasePointerCapture(event.pointerId)
        const moved = Math.abs(box.to.x - box.from.x) > MIN_DRAG || Math.abs(box.to.y - box.from.y) > MIN_DRAG
        setBox(null)
        if (moved) onEnd()
        else onClear()
      },
    },
  }
}
