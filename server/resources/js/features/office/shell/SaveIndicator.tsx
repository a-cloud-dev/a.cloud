import { CloudCheckIcon, CloudOffIcon, RefreshCwIcon } from 'lucide-react'
import { useT, type MessageKey } from '@/i18n'
import { Icon, type LucideIcon } from '@/ui/Icon'
import { Tooltip } from '@/ui/kit'
import { cn } from '@/ui/cn'
import type { BlockedReason, SaveStatus } from '../port/types'

const BLOCKED_LABELS: Record<BlockedReason, MessageKey> = { locked: 'office.save.locked', viewer: 'office.save.viewer', too_large: 'office.save.tooLarge', rejected: 'office.save.rejected' }

type Look = { icon: LucideIcon; label: MessageKey; warn: boolean; spin?: boolean }

function lookOf(status: SaveStatus): Look {
  switch (status.kind) {
    case 'saved':
      return { icon: CloudCheckIcon, label: 'office.save.saved', warn: false }
    case 'dirty':
    case 'saving':
      return { icon: RefreshCwIcon, label: 'office.save.saving', warn: false, spin: true }
    case 'retrying':
      return { icon: CloudOffIcon, label: 'office.save.retrying', warn: true }
    case 'conflict':
      return { icon: CloudOffIcon, label: 'office.save.conflict', warn: true }
    case 'blocked':
      return { icon: CloudOffIcon, label: BLOCKED_LABELS[status.reason], warn: true }
  }
}

export function SaveIndicator({ status, compact }: { status: SaveStatus; compact: boolean }) {
  const t = useT()
  const look = lookOf(status)
  const text = t(look.label)
  return (
    <Tooltip label={text}>
      <div role="status" aria-label={text} tabIndex={compact && look.warn ? 0 : undefined} className={cn('flex h-dense shrink-0 items-center gap-1 rounded-sm px-1.5', look.warn ? 'text-destructive' : 'text-subtle')}>
        <Icon icon={look.icon} size={14} className={look.spin ? 'animate-spin' : undefined} />
        {compact ? null : <span className={cn('text-xs whitespace-nowrap', !look.warn && 'hidden lg:inline')}>{text}</span>}
      </div>
    </Tooltip>
  )
}
