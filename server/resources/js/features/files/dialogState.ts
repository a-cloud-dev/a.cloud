import type { FileEntry } from '@/types/api'

export type TransferMode = 'move' | 'copy'

export type Dialog =
  | { kind: 'none' }
  | { kind: 'rename'; entry: FileEntry }
  | { kind: 'transfer'; entries: readonly FileEntry[]; mode: TransferMode }
  | { kind: 'share'; entry: FileEntry }
  | { kind: 'shareMany'; entries: readonly FileEntry[] }
  | { kind: 'purge'; entries: readonly FileEntry[] }
  | { kind: 'emptyTrash' }
  | { kind: 'shortcuts' }

export type OpenDialog = Exclude<Dialog, { kind: 'none' }>

export type DialogEvent = { type: 'open'; dialog: OpenDialog } | { type: 'close'; dialog: Dialog }

export const noDialog: Dialog = { kind: 'none' }

export function reduceDialog(state: Dialog, event: DialogEvent): Dialog {
  switch (event.type) {
    case 'open':
      return event.dialog
    case 'close':
      return state === event.dialog ? noDialog : state
  }
}
