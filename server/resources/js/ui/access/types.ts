
type AccessPicture = 'person' | 'group' | 'none'

export type AccessTarget = { key: string; name: string; note?: string; picture: AccessPicture; src?: string | null }

export type AccessEntry = AccessTarget & { role: string }

export type AccessRole = { value: string; label: string; description?: string }

type AccessLinkRules = { passwordRequired: boolean; expiryDays: number | null }

export type AccessLink = { isOpen: boolean; expires: string | null; earliest?: string; hasPassword: boolean; rules?: AccessLinkRules }

export type AccessLinkChange = { kind: 'open'; isOpen: boolean; password?: string } | { kind: 'expires'; expires: string | null } | { kind: 'password'; password: string | null }

export type AccessDialogProps = {
  title: string
  description?: string
  state: 'loading' | 'ready'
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
