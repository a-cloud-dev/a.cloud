import { cn } from '../cn'
import { useMicLevel } from '../hooks/useMicLevel'

const BARS = Array.from({ length: 16 }, (_, index) => index)

export function MicLevel({ stream }: { stream: MediaStream | null }) {
  const level = useMicLevel(stream)
  return (
    <div aria-hidden data-slot="mic-level" data-active={level > 0} className="flex h-1.5 gap-0.5">
      {BARS.map((bar) => (
        <span key={bar} className={cn('flex-1 rounded-sm transition-colors duration-100', bar < Math.ceil(level * BARS.length) ? 'bg-signal-green' : 'bg-border')} />
      ))}
    </div>
  )
}
