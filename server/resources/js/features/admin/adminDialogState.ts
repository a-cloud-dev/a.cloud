import type { AdminUser } from '@/types/api'

export type UserDialog =
  | { kind: 'none' }
  | { kind: 'create' }
  | { kind: 'edit'; user: AdminUser }
  | { kind: 'reset'; user: AdminUser }
  | { kind: 'delete'; user: AdminUser }

type UserDialogEvent = { type: 'open'; dialog: Exclude<UserDialog, { kind: 'none' }> } | { type: 'close'; dialog: UserDialog }

export const noUserDialog: UserDialog = { kind: 'none' }

export function reduceUserDialog(state: UserDialog, event: UserDialogEvent): UserDialog {
  switch (event.type) {
    case 'open':
      return event.dialog
    case 'close':
      return state === event.dialog ? noUserDialog : state
  }
}

export function quotaOf(value: FormDataEntryValue | undefined): number | null {
  return typeof value === 'string' && value !== '' ? Number(value) : null
}
