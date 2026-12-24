import type { SearchKind } from '@/types/api'
import type { MessageKey } from '@/i18n'
import type { LucideIcon } from '@/ui/Icon'
import { FileIcon, PuzzleIcon, UserIcon } from 'lucide-react'

export const KIND_ICON: Record<SearchKind, LucideIcon> = {
  file: FileIcon,
  person: UserIcon,
  plugin: PuzzleIcon,
}

export const KIND_LABEL: Record<SearchKind, MessageKey> = {
  file: 'shell.kind.file',
  person: 'shell.kind.person',
  plugin: 'shell.kind.plugin',
}
