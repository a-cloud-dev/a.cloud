import { ArrowUpRightIcon, BadgeCheckIcon, BellIcon, BellRingIcon, BookOpenIcon, BookUserIcon, BotIcon, ClockIcon, CloudIcon, ContactIcon, DatabaseIcon, EthernetPortIcon, FolderIcon, GlobeIcon, KeyRoundIcon, LinkIcon, ListFilterIcon, type LucideIcon, MailIcon, MessageSquareIcon, PaperclipIcon, PenToolIcon, PhoneIcon, RefreshCwIcon, SearchIcon, SendIcon, ServerIcon, ShieldQuestionIcon, SlidersHorizontalIcon, UsersIcon } from 'lucide-react'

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
  'acloud:platform/chat': MessageSquareIcon,
  'acloud:platform/calls': PhoneIcon,
  'acloud:platform/mail': MailIcon,
  'acloud:platform/mail-submission': SendIcon,
  'acloud:platform/mail-delivery': ListFilterIcon,
  'acloud:platform/secrets': KeyRoundIcon,
  'acloud:platform/files': FolderIcon,
  'acloud:platform/http-client': CloudIcon,
  'acloud:platform/collections': BookUserIcon,
  'acloud:platform/assistant-tools': BotIcon,
  'acloud:surface': PenToolIcon,
}

export function permissionIcon(capability: string): LucideIcon {
  return (Object.hasOwn(ICONS, capability) ? ICONS[capability] : undefined) ?? ShieldQuestionIcon
}
