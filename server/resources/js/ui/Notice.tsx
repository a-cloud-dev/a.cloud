import type { ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useT } from '@/i18n'
import { XIcon } from 'lucide-react'
import { Button, IconButton } from './Button'
import { noticeHost } from './dom/noticeHost'
import type { LucideIcon } from './Icon'

export type NoticeAction = { id: string; label: string; icon?: LucideIcon; tone?: 'primary' | 'danger' }

type Props = { label: string; title: string; text?: string; leading?: ReactNode; actions: readonly NoticeAction[]; onAction: (id: string) => void; onClose?: () => void; polite?: boolean }

const VARIANTS = { primary: 'filled', danger: 'danger' } as const

export function Notice({ label, title, text, leading, actions, onAction, onClose, polite }: Props) {
  const t = useT()
  return createPortal(
    <div role="group" aria-label={label} data-slot="notice" className="pointer-events-auto flex w-full flex-col gap-3 rounded-lg border border-border bg-popover p-4 text-popover-foreground shadow-md">
      <div className="flex items-start gap-3">
        {leading}
        <div className="min-w-0 flex-1">
          <p className="text-sm font-semibold break-words">{title}</p>
          {text ? <p className="text-sm break-words whitespace-pre-line text-muted-foreground">{text}</p> : null}
        </div>
        {onClose ? <IconButton small icon={XIcon} label={t('common.close')} tip={false} onClick={onClose} /> : null}
      </div>
      {actions.length > 0 ? (
        <div className="flex flex-wrap justify-end gap-2">
          {actions.map((action) => (
            <Button key={action.id} variant={action.tone ? VARIANTS[action.tone] : 'outlined'} icon={action.icon} onClick={() => onAction(action.id)}>
              {action.label}
            </Button>
          ))}
        </div>
      ) : null}
    </div>,
    noticeHost(polite ? 'polite' : 'assertive'),
  )
}
