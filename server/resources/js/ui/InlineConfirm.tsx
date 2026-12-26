import type { KeyboardEvent } from 'react'
import { useT } from '@/i18n'
import { Button } from './Button'
import { TableRow } from './Table'

export type ConfirmProps = { title: string; description?: string; confirmLabel: string; busy?: boolean; danger?: boolean; onConfirm: () => void; onCancel: () => void }

export function InlineConfirm({ title, description, confirmLabel, busy = false, danger = true, onConfirm, onCancel }: ConfirmProps) {
  const t = useT()
  const onKeyDown = (event: KeyboardEvent) => {
    event.stopPropagation()
    if (event.key !== 'Escape') return
    event.preventDefault()
    onCancel()
  }
  return (
    <div data-slot="inline-confirm" role="group" aria-label={title} onKeyDown={onKeyDown} onClick={(event) => event.stopPropagation()} className="flex w-full flex-wrap items-center gap-x-4 gap-y-2 bg-sidebar px-3 py-2 whitespace-normal">
      <div role="alert" className="min-w-40 flex-1 text-sm">
        <p className="font-medium text-foreground">{title}</p>
        {description ? <p className="text-muted-foreground">{description}</p> : null}
      </div>
      <div className="flex shrink-0 items-center gap-2">
        <Button compact autoFocus onClick={onCancel}>
          {t('common.cancel')}
        </Button>
        <Button compact variant={danger ? 'danger' : 'filled'} disabled={busy} onClick={onConfirm}>
          {confirmLabel}
        </Button>
      </div>
    </div>
  )
}

export function ConfirmRow({ columns, ...confirm }: ConfirmProps & { columns: number }) {
  return (
    <TableRow>
      <td colSpan={columns}>
        <InlineConfirm {...confirm} />
      </td>
    </TableRow>
  )
}
