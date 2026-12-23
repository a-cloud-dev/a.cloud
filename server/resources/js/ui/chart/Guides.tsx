import { linePath } from './paths'
import type { ChartLevel, ChartTarget, Frame } from './types'

export function Guides({ frame, target, average }: { frame: Frame; target?: ChartTarget; average?: ChartLevel }) {
  return (
    <>
      {target ? (
        <g data-target className="stroke-subtle">
          <path d={linePath(target.values, frame)} fill="none" strokeWidth={1.5} strokeDasharray="5 4" strokeLinecap="round" />
        </g>
      ) : null}
      {average ? (
        <g data-average>
          <line x1={0} x2={frame.width} y1={frame.y(average.value)} y2={frame.y(average.value)} className="stroke-muted-foreground" strokeWidth={1.5} />
        </g>
      ) : null}
    </>
  )
}
