import { markerPath, type Look } from './series'
import type { ChartKind } from './types'

export function Key({ kind, look }: { kind: ChartKind | 'target' | 'average'; look?: Look }) {
  const color = look?.color
  return (
    <svg aria-hidden width={16} height={12} viewBox="0 0 16 12" className="shrink-0">
      {kind === 'target' || kind === 'average' ? (
        <line x1={1} x2={15} y1={6} y2={6} strokeWidth={1.5} strokeDasharray={kind === 'target' ? '4 3' : undefined} className={kind === 'target' ? 'stroke-subtle' : 'stroke-muted-foreground'} />
      ) : null}
      {kind === 'line' && look ? <line x1={0} x2={16} y1={6} y2={6} stroke={color} strokeWidth={2} strokeDasharray={look.dash ? '4 2' : undefined} /> : null}
      {(kind === 'line' || kind === 'points') && look ? <path d={markerPath(look.shape, 8, 6, 3.5)} fill={color} /> : null}
      {kind === 'bar' || kind === 'area' ? <rect x={3} y={1} width={10} height={10} rx={2} fill={color} /> : null}
    </svg>
  )
}
