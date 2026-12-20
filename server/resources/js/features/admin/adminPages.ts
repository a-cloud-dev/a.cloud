import type { LucideIcon } from 'lucide-react'
import type { MessageKey } from '@/i18n'
import { ActivityIcon, HardDriveIcon, KeyRoundIcon, LayoutDashboardIcon, MailIcon, NetworkIcon, ReceiptTextIcon, SearchIcon, SettingsIcon, ShieldIcon, SparklesIcon, UserIcon, UsersRoundIcon } from 'lucide-react'

export type AdminEntry = { href: string; icon: LucideIcon; label: MessageKey; body: MessageKey }

export const adminPages: readonly AdminEntry[] = [
  { href: '/admin', icon: LayoutDashboardIcon, label: 'admin.nav.home', body: 'admin.home.overviewBody' },
  { href: '/admin/users', icon: UserIcon, label: 'admin.nav.users', body: 'admin.home.usersBody' },
  { href: '/admin/groups', icon: UsersRoundIcon, label: 'admin.nav.groups', body: 'admin.home.groupsBody' },
  { href: '/admin/permissions', icon: KeyRoundIcon, label: 'admin.nav.permissions', body: 'admin.home.permissionsBody' },
  { href: '/admin/mail', icon: MailIcon, label: 'admin.nav.mail', body: 'admin.home.mailBody' },
  { href: '/admin/search', icon: SearchIcon, label: 'admin.nav.search', body: 'admin.home.searchBody' },
  { href: '/admin/ai', icon: SparklesIcon, label: 'admin.nav.ai', body: 'admin.home.aiBody' },
  { href: '/admin/network', icon: NetworkIcon, label: 'admin.nav.network', body: 'admin.home.networkBody' },
  { href: '/admin/team-folders', icon: HardDriveIcon, label: 'admin.nav.storage', body: 'admin.home.storageBody' },
  { href: '/admin/health', icon: ActivityIcon, label: 'admin.nav.health', body: 'admin.home.healthBody' },
  { href: '/admin/sso', icon: ShieldIcon, label: 'admin.nav.security', body: 'admin.home.securityBody' },
  { href: '/admin/audit', icon: ReceiptTextIcon, label: 'admin.nav.audit', body: 'admin.home.auditBody' },
  { href: '/admin/settings', icon: SettingsIcon, label: 'admin.nav.settings', body: 'admin.home.settingsBody' },
]
