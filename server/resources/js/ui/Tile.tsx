import type { ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { isOutside } from '@a-cloud/ui/outside'
import { OutsideLink } from './OutsideLink'
import { cn } from './shadcn/utils'
import { WarningSign } from './WarningSign'

type Props = { children?: ReactNode; leading?: ReactNode; title?: ReactNode; description?: ReactNode; trailing?: ReactNode; href?: string; download?: boolean; onClick?: () => void; selected?: boolean; dashed?: boolean; flush?: boolean; titleLines?: 1 | 2; wrapped?: boolean; warning?: boolean; label?: string; className?: string }

export function Tile({ children, leading, title, description, trailing, href, download = false, onClick, selected = false, dashed = false, flush = false, titleLines = 1, wrapped = false, warning = false, label, className }: Props) {
  const pressable = href !== undefined || onClick !== undefined
  const classes = cn(
    'block min-w-0 overflow-hidden rounded-md border border-border bg-card text-left text-sm text-foreground',
    !flush && 'p-3',
    titleLines === 2 && 'flex flex-col',
    dashed && 'border-dashed',
    pressable && 'cursor-pointer no-underline outline-none hover:bg-sidebar focus-visible:ring-2 focus-visible:ring-ring/40',
    selected && 'border-primary ring-1 ring-primary',
    className,
  )
  const words = description ? <span className={cn('text-xs', warning ? 'text-foreground' : 'text-muted-foreground', wrapped ? 'line-clamp-2 min-h-8' : 'truncate')}>{description}</span> : null
  const note =
    words && warning ? (
      <span className="flex min-w-0 items-start gap-2">
        <WarningSign />
        {words}
      </span>
    ) : (
      words
    )
  const head =
    title === undefined ? null : (
      <span className={cn('grid min-w-0 gap-2', flush && 'p-3')}>
        <span className="flex min-w-0 items-center gap-3">
          {leading}
          <span className="grid min-w-0 flex-1 gap-0.5">
            <span data-slot="tile-title" className={cn('font-medium', titleLines === 2 ? 'line-clamp-2 wrap-break-word' : 'truncate')}>{title}</span>
            {wrapped ? null : note}
          </span>
          {trailing}
        </span>
        {wrapped ? note : null}
      </span>
    )
  const body = (
    <>
      {children}
      {head}
    </>
  )
  if (href !== undefined && (download || isOutside(href))) {
    const Anchor = download ? 'a' : OutsideLink
    return (
      <Anchor data-slot="tile" href={href} download={download || undefined} aria-label={label} className={classes}>
        {body}
      </Anchor>
    )
  }
  if (href !== undefined) {
    return (
      <Link data-slot="tile" href={href} onClick={onClick} aria-label={label} aria-current={selected ? 'true' : undefined} className={classes}>
        {body}
      </Link>
    )
  }
  if (onClick) {
    return (
      <button data-slot="tile" type="button" onClick={onClick} aria-label={label} aria-pressed={selected || undefined} className={cn(classes, 'w-full')}>
        {body}
      </button>
    )
  }
  return (
    <div data-slot="tile" aria-label={label} className={classes}>
      {body}
    </div>
  )
}
