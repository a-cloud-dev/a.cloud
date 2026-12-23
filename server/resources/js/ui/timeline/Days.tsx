import type { Span } from './time'
import type { TimelineFormat } from './types'

const CHIP = 'pointer-events-none absolute top-2 z-10 rounded-sm bg-foreground px-1.5 text-xs leading-5 whitespace-nowrap text-background tabular-nums'

export function Days({ span, left, width, format }: { span: Span; left: number; width: number; format: TimelineFormat }) {
  return (
    <span aria-hidden>
      <span data-day className={`${CHIP} -translate-x-full`} style={{ left: left - 8 }}>
        {format.day(span.start)}
      </span>
      <span data-day className={CHIP} style={{ left: left + width + 8 }}>
        {format.day(span.end)}
      </span>
    </span>
  )
}
