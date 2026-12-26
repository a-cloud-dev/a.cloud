import { Dialog } from './Dialog'

type Props = { title: string; description: string; confirmLabel: string; onConfirm: () => void; onCancel: () => void; danger?: boolean }

export function ConfirmDialog({ title, description, confirmLabel, onConfirm, onCancel, danger = true }: Props) {
  return (
    <Dialog
      onClose={onCancel}
      title={title}
      description={description}
      confirm={{ label: confirmLabel, run: onConfirm, danger }}
    />
  )
}
