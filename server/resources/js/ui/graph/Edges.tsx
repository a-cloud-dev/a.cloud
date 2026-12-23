import type { PointerEvent } from 'react'
import type { Shape } from './shapes'

type Props = { shapes: readonly Shape[]; picked: string | null; loose: { path: string; head: string } | null; onPick?: (shape: Shape, event: PointerEvent) => void }

export function Edges({ shapes, picked, loose, onPick }: Props) {
  return (
    <svg aria-hidden className="pointer-events-none absolute top-0 left-0 overflow-visible" width={1} height={1} fill="none" strokeLinecap="round" strokeLinejoin="round">
      {shapes.map((shape) => {
        const on = picked === shape.key
        const press = onPick ? (event: PointerEvent) => onPick(shape, event) : undefined
        return (
          <g key={shape.key} data-edge={shape.key} className="group/edge">
            <path d={`${shape.path}${shape.head}`} strokeWidth={on ? 2.5 : 1.5} className={on ? 'stroke-primary' : onPick ? 'stroke-subtle group-hover/edge:stroke-primary' : 'stroke-subtle'} />
            {press ? <path data-hit d={shape.path} stroke="transparent" strokeWidth={16} className="pointer-events-auto cursor-pointer" style={{ pointerEvents: 'stroke' }} onPointerDown={press} /> : null}
            {shape.label ? (
              <text
                x={shape.middle.x}
                y={shape.middle.y}
                textAnchor="middle"
                dominantBaseline="central"
                strokeWidth={6}
                paintOrder="stroke"
                className={`stroke-background text-xs ${on ? 'fill-primary' : 'fill-muted-foreground'} ${press ? 'pointer-events-auto cursor-pointer' : ''}`}
                onPointerDown={press}
              >
                {shape.label}
              </text>
            ) : null}
          </g>
        )
      })}
      {loose ? <path d={`${loose.path}${loose.head}`} strokeWidth={1.5} strokeDasharray="4 3" className="stroke-primary" /> : null}
    </svg>
  )
}
