import type { AdminAppView } from '@/types/api'
import { ArrowUpRightIcon, BadgeCheckIcon, BellIcon, BellRingIcon, BookOpenIcon, BotIcon, ClockIcon, CloudIcon, ContactIcon, DatabaseIcon, EthernetPortIcon, FolderIcon, GlobeIcon, HardDriveIcon, IdCardIcon, KeyRoundIcon, LinkIcon, type LucideIcon, PaperclipIcon, PenToolIcon, RefreshCwIcon, SearchIcon, SendIcon, ServerIcon, ShieldQuestionIcon, SlidersHorizontalIcon, UsersIcon } from 'lucide-react'

const DEVICE_STORE = 'acloud:device-store'

const ICONS: Readonly<Record<string, LucideIcon>> = {
  http: GlobeIcon,
  inbound: EthernetPortIcon,
  'inbound-plain': EthernetPortIcon,
  outbound: ArrowUpRightIcon,
  'outbound-any': ArrowUpRightIcon,
  lookups: BookOpenIcon,
  serve: ServerIcon,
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
  'acloud:platform/profiles': IdCardIcon,
  'acloud:platform/mail-submission': SendIcon,
  'acloud:platform/secrets': KeyRoundIcon,
  'acloud:platform/files': FolderIcon,
  'acloud:platform/http-client': CloudIcon,
  'acloud:platform/assistant-tools': BotIcon,
  'acloud:surface': PenToolIcon,
  [DEVICE_STORE]: HardDriveIcon,
}

export function permissionIcon(capability: string): LucideIcon {
  return (Object.hasOwn(ICONS, capability) ? ICONS[capability] : undefined) ?? ShieldQuestionIcon
}

export const mayKeepOnDevices = ({ permissions, versions }: Pick<AdminAppView, 'permissions' | 'versions'>): boolean => [permissions, ...versions.map((version) => version.permissions)].flat().some(({ permission }) => permission.capability === DEVICE_STORE)
