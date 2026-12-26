import { useT } from '@/i18n'
import { Button } from './Button'
import { Dialog } from './Dialog'

type Props = { title: string; description: string; confirmLabel: string; onConfirm: () => void; onCancel: () => void; danger?: boolean }

export function ConfirmDialog({ title, description, confirmLabel, onConfirm, onCancel, danger = true }: Props) {
  const t = useT()
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onCancel())}
      title={title}
      description={description}
      actions={
        <>
          <Button onClick={onCancel}>{t('common.cancel')}</Button>
          <Button variant={danger ? 'danger' : 'filled'} onClick={onConfirm}>
            {confirmLabel}
          </Button>
        </>
      }
    />
  )
}
