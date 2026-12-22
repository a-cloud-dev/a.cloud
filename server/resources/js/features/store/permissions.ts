import { BadgeCheckIcon, BellIcon, BellRingIcon, ClockIcon, ContactIcon, DatabaseIcon, FilePenIcon, FileTextIcon, GlobeIcon, LinkIcon, MailIcon, PaperclipIcon, RefreshCwIcon, SearchIcon, ShieldQuestionIcon, SlidersHorizontalIcon, UsersIcon, type LucideIcon } from 'lucide-react'

const ICONS: Readonly<Record<string, LucideIcon>> = {
  http: GlobeIcon,
  'files:read': FileTextIcon,
  'files:write': FilePenIcon,
  'users:read': UsersIcon,
  'mail:send': MailIcon,
  'events:emit': BellIcon,
  'entity:links': LinkIcon,
  'storage:kv': SlidersHorizontalIcon,
  'storage:collections': DatabaseIcon,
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
}

export function permissionIcon(capability: string): LucideIcon {
  return (Object.hasOwn(ICONS, capability) ? ICONS[capability] : undefined) ?? ShieldQuestionIcon
}
