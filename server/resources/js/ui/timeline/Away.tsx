import { ChevronLeft, ChevronRight } from 'lucide-react'
import type { Span } from './time'

type Props = { span: Span; from: number; dayWidth: number; seen: readonly [number, number]; label: string; onShow: () => void }

export function Away({ span, from, dayWidth, seen, label, onShow }: Props) {
  const before = (span.end + 1 - from) * dayWidth <= seen[0]
  if (!before && (span.start - from) * dayWidth < seen[1]) return null
  const Icon = before ? ChevronLeft : ChevronRight
  return (
    <button
      type="button"
      tabIndex={-1}
      aria-label={label}
      title={label}
      onClick={onShow}
      className="absolute top-2 flex size-5 cursor-pointer items-center justify-center rounded-full border border-border bg-background text-subtle shadow-sm hover:text-foreground"
      style={{ left: before ? seen[0] + 6 : seen[1] - 26 }}
    >
      <Icon aria-hidden className="size-3.5" />
    </button>
  )
}
