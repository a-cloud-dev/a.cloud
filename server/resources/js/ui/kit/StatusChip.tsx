import type { ReactElement } from 'react'
import { glyph, type LucideIcon } from '../Icon'
import { isRouterHref, isSafeHref } from '../linkTarget'
import { SIGNAL_TEXT, SIGNAL_TINT, type Signal } from '../theme/signal'
import { ENTRY_GROUND } from '../theme/entryFill'
import { cn } from '../shadcn/utils'
import { CHIP } from './chip'

export type ChipTone = 'neutral' | 'primary' | 'success' | 'warning' | 'error'

type Props = { label: string; icon?: LucideIcon | ReactElement; tone?: ChipTone; signal?: Signal; outlined?: boolean; tinted?: boolean; href?: string; title?: string; spaced?: boolean; cut?: boolean }

const TONES: Record<ChipTone, Signal> = { neutral: 'gray', primary: 'indigo', success: 'green', warning: 'amber', error: 'red' }

export function StatusChip({ label, icon, tone = 'neutral', signal, outlined = false, tinted = false, href, title, spaced, cut }: Props) {
  const hue = signal ?? TONES[tone]
  const neutral = tone === 'neutral' && !signal
  const leading = icon ? <span className={cn('inline-flex', neutral ? 'text-muted-foreground' : SIGNAL_TEXT[hue])}>{glyph(icon, 14)}</span> : (outlined && neutral) || tinted ? null : <span className={cn('size-2 shrink-0 rounded-full', ENTRY_GROUND[hue])} />
  const safeHref = href && isSafeHref(href) ? href : undefined
  const external = safeHref !== undefined && !isRouterHref(safeHref)
  const classes = cn(CHIP, 'max-w-full gap-1.5 bg-muted px-1.5 py-0.5 text-foreground', outlined && 'border border-border bg-transparent', safeHref && 'hover:bg-accent', tinted && SIGNAL_TINT[hue], spaced && 'mb-4', cut && 'shrink')
  const content = (
    <>
      {leading}
      <span title={cut ? label : undefined} className={cn('min-w-0', cut && 'truncate')}>{label}</span>
    </>
  )
  return safeHref ? (
    <a data-slot="status-chip" href={safeHref} title={title} target={external ? '_blank' : undefined} rel={external ? 'noopener noreferrer' : undefined} className={classes}>
      {content}
    </a>
  ) : (
    <span data-slot="status-chip" title={title} className={classes}>
      {content}
    </span>
  )
}
