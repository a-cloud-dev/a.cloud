import type { SearchKind } from '@/types/api'
import type { MessageKey } from '@/i18n'
import type { LucideIcon } from '@/ui/Icon'
import { ContactIcon, FileIcon, PuzzleIcon, UserIcon } from 'lucide-react'

export const KIND_ICON: Record<SearchKind, LucideIcon> = {
  file: FileIcon,
  contact: ContactIcon,
  person: UserIcon,
  plugin: PuzzleIcon,
}

export const KIND_LABEL: Record<SearchKind, MessageKey> = {
  file: 'shell.kind.file',
  contact: 'shell.kind.contact',
  person: 'shell.kind.person',
  plugin: 'shell.kind.plugin',
}
