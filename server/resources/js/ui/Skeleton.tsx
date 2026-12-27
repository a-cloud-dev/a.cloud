import { cn } from './shadcn/utils'

type Props = { width?: number | string; height?: number | string; className?: string; rows?: number; label?: string }

function Bar({ width, height, className }: Omit<Props, 'rows' | 'label'>) {
  return <div aria-hidden className={cn('h-4 w-full animate-pulse rounded-md bg-muted', className)} style={{ width, height }} />
}

export function Skeleton({ rows, label, className, ...size }: Props) {
  if (rows === undefined) return <Bar className={className} {...size} />
  return (
    <div role="status" aria-busy="true" aria-label={label} data-slot="skeleton" className={cn('grid gap-2', className)}>
      {Array.from({ length: rows }, (_, index) => (
        <Bar key={index} className={cn('h-5', index % 3 === 1 && 'w-4/5', index % 3 === 2 && 'w-2/3')} />
      ))}
    </div>
  )
}
