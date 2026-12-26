import type { DateLocale } from '../kit/dateText'

export type AccessPicture = 'person' | 'group' | 'none'

export type AccessTarget = { key: string; name: string; note?: string; picture: AccessPicture }

export type AccessEntry = AccessTarget & { role: string }

export type AccessRole = { value: string; label: string; description?: string }

export type AccessLink = { isOpen: boolean; role: string; expires: string | null; earliest?: string; hasPassword: boolean }

export type AccessLinkChange = { kind: 'open'; isOpen: boolean } | { kind: 'role'; role: string } | { kind: 'expires'; expires: string | null } | { kind: 'password'; password: string | null }

export type AccessDialogProps = {
  title: string
  description?: string
  state: 'loading' | 'ready'
  locale: DateLocale
  roles: readonly AccessRole[]
  entries: readonly AccessEntry[]
  owner?: AccessTarget
  query: string
  matches: readonly AccessTarget[] | null
  newRole?: string
  link?: AccessLink
  onQuery: (query: string) => void
  onNewRole?: (role: string) => void
  onAdd: (key: string) => void
  onRole: (key: string, role: string) => void
  onRemove: (key: string) => void
  onLink?: (change: AccessLinkChange) => void
  onCopyLink?: () => void
  onClose: () => void
}
