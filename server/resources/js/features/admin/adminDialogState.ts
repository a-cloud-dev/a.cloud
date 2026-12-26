import type { AdminUser } from '@/types/api'

export type UserDialog =
  | { kind: 'none' }
  | { kind: 'create' }
  | { kind: 'edit'; user: AdminUser }
  | { kind: 'reset'; user: AdminUser }
  | { kind: 'delete'; user: AdminUser }

export type UserDialogEvent = { type: 'open'; dialog: Exclude<UserDialog, { kind: 'none' }> } | { type: 'close'; dialog: UserDialog }

export const noUserDialog: UserDialog = { kind: 'none' }

export function reduceUserDialog(state: UserDialog, event: UserDialogEvent): UserDialog {
  switch (event.type) {
    case 'open':
      return event.dialog
    case 'close':
      return state === event.dialog ? noUserDialog : state
  }
}

const BYTES_PER_GB = 1000 ** 3

export function quotaToBytes(value: FormDataEntryValue | undefined): number | null {
  if (typeof value !== 'string' || value.trim() === '') return null
  const parsed = Number(value.replace(',', '.'))
  return Number.isFinite(parsed) && parsed > 0 ? Math.round(parsed * BYTES_PER_GB) : null
}

export function quotaToGb(bytes: number | null): string {
  if (bytes === null) return ''
  return String(Math.round((bytes / BYTES_PER_GB) * 100) / 100)
}
