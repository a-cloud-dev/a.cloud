import type { LucideIcon } from 'lucide-react'
import type { MessageKey } from '@/i18n'
import { ActivityIcon, BlocksIcon, FileCogIcon, HardDriveIcon, KeyRoundIcon, LayoutDashboardIcon, LayoutGridIcon, SendIcon, NetworkIcon, ReceiptTextIcon, SearchIcon, SettingsIcon, ShieldIcon, SparklesIcon, UserIcon, UsersRoundIcon } from 'lucide-react'

type AdminEntry = { href: string; icon: LucideIcon; label: MessageKey; body: MessageKey; owns?: string }

export const adminPages: readonly AdminEntry[] = [
  { href: '/admin', icon: LayoutDashboardIcon, label: 'admin.nav.home', body: 'admin.home.overviewBody' },
  { href: '/admin/users', icon: UserIcon, label: 'admin.nav.users', body: 'admin.home.usersBody' },
  { href: '/admin/groups', icon: UsersRoundIcon, label: 'admin.nav.groups', body: 'admin.home.groupsBody' },
  { href: '/admin/permissions', icon: KeyRoundIcon, label: 'admin.nav.permissions', body: 'admin.home.permissionsBody' },
  { href: '/admin/sending', icon: SendIcon, label: 'admin.nav.sending', body: 'admin.home.sendingBody' },
  { href: '/admin/search', icon: SearchIcon, label: 'admin.nav.search', body: 'admin.home.searchBody' },
  { href: '/admin/ai', icon: SparklesIcon, label: 'admin.nav.ai', body: 'admin.home.aiBody' },
  { href: '/admin/network', icon: NetworkIcon, label: 'admin.nav.network', body: 'admin.home.networkBody' },
  { href: '/store?section=installed', owns: '/admin/apps', icon: LayoutGridIcon, label: 'admin.nav.apps', body: 'admin.home.appsBody' },
  { href: '/admin/store', icon: BlocksIcon, label: 'admin.nav.store', body: 'admin.home.storeBody' },
  { href: '/admin/managers', icon: FileCogIcon, label: 'admin.nav.managers', body: 'admin.home.managersBody' },
  { href: '/admin/team-folders', icon: HardDriveIcon, label: 'admin.nav.storage', body: 'admin.home.storageBody' },
  { href: '/admin/health', icon: ActivityIcon, label: 'admin.nav.health', body: 'admin.home.healthBody' },
  { href: '/admin/sso', icon: ShieldIcon, label: 'admin.nav.security', body: 'admin.home.securityBody' },
  { href: '/admin/audit', icon: ReceiptTextIcon, label: 'admin.nav.audit', body: 'admin.home.auditBody' },
  { href: '/admin/settings', icon: SettingsIcon, label: 'admin.nav.settings', body: 'admin.home.settingsBody' },
]
