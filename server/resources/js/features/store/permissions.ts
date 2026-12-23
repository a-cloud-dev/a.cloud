import { BadgeCheckIcon, BellIcon, BellRingIcon, BookUserIcon, BotIcon, CalendarClockIcon, ClockIcon, CloudIcon, ContactIcon, DatabaseIcon, FolderIcon, GlobeIcon, KeyRoundIcon, LinkIcon, PaperclipIcon, PenToolIcon, RefreshCwIcon, SearchIcon, ShieldQuestionIcon, SlidersHorizontalIcon, UsersIcon, type LucideIcon } from 'lucide-react'

const ICONS: Readonly<Record<string, LucideIcon>> = {
  http: GlobeIcon,
  'service-identity': BadgeCheckIcon,
  'acloud:platform/identity': UsersIcon,
  'acloud:platform/authorization': LinkIcon,
  'acloud:platform/sql': DatabaseIcon,
  'acloud:platform/config': SlidersHorizontalIcon,
  'acloud:platform/events': BellIcon,
  'acloud:platform/jobs': ClockIcon,
  'acloud:platform/notifications': BellRingIcon,
  'acloud:platform/directory': ContactIcon,
  'acloud:platform/search': SearchIcon,
  'acloud:platform/live': RefreshCwIcon,
  'acloud:platform/blobs': PaperclipIcon,
  'acloud:platform/secrets': KeyRoundIcon,
  'acloud:platform/files': FolderIcon,
  'acloud:platform/http-client': CloudIcon,
  'acloud:platform/collections': BookUserIcon,
  'acloud:platform/scheduling': CalendarClockIcon,
  'acloud:platform/assistant-tools': BotIcon,
  'acloud:surface': PenToolIcon,
}

export function permissionIcon(capability: string): LucideIcon {
  return (Object.hasOwn(ICONS, capability) ? ICONS[capability] : undefined) ?? ShieldQuestionIcon
}
