import { BadgeCheckIcon, BellIcon, BellRingIcon, BookUserIcon, CalendarClockIcon, ClockIcon, ContactIcon, DatabaseIcon, GlobeIcon, LinkIcon, PaperclipIcon, RefreshCwIcon, SearchIcon, ShieldQuestionIcon, SlidersHorizontalIcon, UsersIcon, type LucideIcon } from 'lucide-react'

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
  'acloud:platform/collections': BookUserIcon,
  'acloud:platform/scheduling': CalendarClockIcon,
}

export function permissionIcon(capability: string): LucideIcon {
  return (Object.hasOwn(ICONS, capability) ? ICONS[capability] : undefined) ?? ShieldQuestionIcon
}
