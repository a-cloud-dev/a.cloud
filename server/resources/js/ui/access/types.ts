import type { DateLocale } from '../kit/dateText'

export type AccessPicture = 'person' | 'group' | 'none'

export type AccessTarget = { key: string; name: string; note?: string; picture: AccessPicture }

export type AccessEntry = AccessTarget & { role: string }

export type AccessRole = { value: string; label: string; description?: string }

export type AccessLink = { isOpen: boolean; role: string; expires: string | null; earliest?: string; hasPassword: boolean }

export type AccessLinkChange = { kind: 'open'; isOpen: boolean } | { kind: 'role'; role: string } | { kind: 'expires'; expires: string | null } | { kind: 'password'; password: string | null }

export type AccessLinkLabels = {
  title: string
  closed: string
  closedHint: string
  open: string
  openHint: string
  expires: string
  pickDate: string
  protect: string
  newPassword: string
  changePassword: string
  save: string
  copy: string
}

export type AccessLabels = {
  add: string
  role: string
  roleOf: string
  remove: string
  done: string
  people?: string
  owner?: string
  suggestions?: string
  noMatches?: string
  addGroup?: string
  empty?: string
  loading?: string
  denied?: string
  failed?: string
  retry?: string
  link?: AccessLinkLabels
}

export type AccessDialogProps = {
  title: string
  description?: string
  density?: 'comfortable' | 'compact'
  state: 'loading' | 'ready' | 'denied' | 'failed'
  locale: DateLocale
  labels: AccessLabels
  roles: readonly AccessRole[]
  entries: readonly AccessEntry[]
  owner?: AccessTarget
  query: string
  matches: readonly AccessTarget[] | null
  newRole?: string
  groups?: readonly AccessTarget[]
  link?: AccessLink
  onQuery: (query: string) => void
  onNewRole?: (role: string) => void
  onAdd: (key: string) => void
  onRole: (key: string, role: string) => void
  onRemove: (key: string) => void
  onRetry?: () => void
  onLink?: (change: AccessLinkChange) => void
  onCopyLink?: () => void
  onClose: () => void
}
