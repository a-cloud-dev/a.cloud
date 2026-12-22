import type { SearchKind } from '@/types/api'
import type { MessageKey } from '@/i18n'
import type { LucideIcon } from '@/ui/Icon'
import { CalendarDaysIcon, ContactIcon, FileIcon, MailIcon, MessageSquareIcon, PuzzleIcon, UserIcon } from 'lucide-react'

export const KIND_ICON: Record<SearchKind, LucideIcon> = {
  file: FileIcon,
  mail: MailIcon,
  chat: MessageSquareIcon,
  event: CalendarDaysIcon,
  contact: ContactIcon,
  person: UserIcon,
  plugin: PuzzleIcon,
}

export const KIND_LABEL: Record<SearchKind, MessageKey> = {
  file: 'shell.kind.file',
  mail: 'shell.kind.mail',
  chat: 'shell.kind.chat',
  event: 'shell.kind.event',
  contact: 'shell.kind.contact',
  person: 'shell.kind.person',
  plugin: 'shell.kind.plugin',
}
