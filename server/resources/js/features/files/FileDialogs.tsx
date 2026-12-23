import type { Dialog } from './dialogState'
import { ShortcutsDialog } from './ShortcutsDialog'
import { TransferDialog } from './TransferDialog'

type Props = { dialog: Extract<Dialog, { kind: 'transfer' | 'shortcuts' }>; parentId: number | null; onClose: () => void }

export default function FileDialogs({ dialog, parentId, onClose }: Props) {
  if (dialog.kind === 'shortcuts') return <ShortcutsDialog onClose={onClose} />
  return parentId === null ? null : <TransferDialog entries={dialog.entries} mode={dialog.mode} startId={parentId} onClose={onClose} />
}
