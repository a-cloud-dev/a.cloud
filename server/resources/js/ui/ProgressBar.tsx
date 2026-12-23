import { cn } from './shadcn/utils'

type Props = {
  value?: number
  label: string
  tone?: 'primary' | 'error' | 'meter'
  className?: string
}

export function ProgressBar({ value, label, tone = 'primary', className }: Props) {
  if (value === undefined) {
    return (
      <div role="progressbar" data-slot="progress" aria-label={label} className={cn('h-1 w-full overflow-hidden rounded-sm bg-muted', className)}>
        <div className="h-full w-full animate-pulse rounded-sm bg-primary motion-reduce:animate-none" />
      </div>
    )
  }
  const clamped = Math.min(1, Math.max(0, Number.isFinite(value) ? value : 0))
  const bad = tone === 'error' || (tone === 'meter' && clamped >= 0.95)
  const warn = tone === 'meter' && clamped >= 0.8
  return (
    <div role="progressbar" data-slot="progress" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(clamped * 100)} className={cn('h-1 w-full overflow-hidden rounded-sm bg-muted', className)}>
      <div className={cn('h-full rounded-sm transition-[width] duration-200', bad ? 'bg-signal-red' : warn ? 'bg-signal-amber' : 'bg-primary')} style={{ width: `${clamped * 100}%` }} />
    </div>
  )
}
