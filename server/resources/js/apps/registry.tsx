import { Suspense, lazy, type ComponentType } from 'react'
import type { Translator, MessageKey } from '@/i18n'
import type { BottomItem, SwitcherApp } from '@/features/shell'
import type { AccessContextView, PluginNavItem } from '@/types/api'
import { Icon } from '@/ui/Icon'
import { accessStateFor } from '@/ui/useAccess'
import { NavSlot } from './NavSlot'
import type { AppId } from './icons'
import { CalendarDaysIcon, HardDriveIcon, HouseIcon, MailIcon, MessageSquareIcon, PuzzleIcon } from 'lucide-react'

export type SuiteApp = {
  id: AppId
  label: MessageKey
  home: string
  prefix: string
  adminOnly: boolean
  hidden?: boolean
  hasNoCreate?: boolean
  needsCalls?: boolean
  Nav: ComponentType
  Search?: ComponentType
  Contribute?: ComponentType
  Extras?: ComponentType
}

function lazySlot(load: () => Promise<{ default: ComponentType }>): ComponentType {
  const Inner = lazy(load)
  return function Slot() {
    return (
      <Suspense fallback={null}>
        <Inner />
      </Suspense>
    )
  }
}

const FilesNav = lazySlot(() => import('@/features/files/light').then((m) => ({ default: m.FilesNav })))
const FilesSearch = lazySlot(() => import('@/features/files/light').then((m) => ({ default: m.SearchBox })))
const FilesContribute = lazySlot(() => import('@/features/files/light').then((m) => ({ default: m.NewMenu })))
const FilesExtras = lazySlot(() => import('@/features/upload').then((m) => ({ default: m.UploadCard })))
const WikiCreate = lazySlot(() => import('@/features/wiki/light').then((m) => ({ default: m.WikiCreate })))
const WikiSearch = lazySlot(() => import('@/features/wiki/light').then((m) => ({ default: m.WikiSearch })))
const MeetNav = lazySlot(() => import('@/features/meet/light').then((m) => ({ default: m.MeetNav })))
const ContactsContribute = lazySlot(() => import('@/features/contacts/light').then((m) => ({ default: m.ContactsCreateButton })))
const StoreNav = lazySlot(() => import('@/features/store/light').then((m) => ({ default: m.StoreNav })))
const StoreSearch = lazySlot(() => import('@/features/store/light').then((m) => ({ default: m.StoreSearch })))
const AdminNav = lazySlot(() => import('@/features/admin/light').then((m) => ({ default: m.AdminNav })))
const AccountNav = lazySlot(() => import('@/features/account/light').then((m) => ({ default: m.AccountNav })))

export function suiteBottom(path: string, t: Translator, counts: { mail?: number; chat?: number } = {}): BottomItem[] {
  return [
    { href: '/home', icon: HouseIcon, label: t('home.title'), active: path === '/home' },
    { href: '/files', icon: HardDriveIcon, label: t('app.files'), active: path.startsWith('/files') },
    { href: '/calendar', icon: CalendarDaysIcon, label: t('app.calendar'), active: path.startsWith('/calendar') },
    { href: '/mail', icon: MailIcon, label: t('app.mail'), active: path.startsWith('/mail'), count: counts.mail },
    { href: '/chat', icon: MessageSquareIcon, label: t('app.chat'), active: path.startsWith('/chat'), count: counts.chat },
  ]
}

export const APPS: readonly SuiteApp[] = [
  { id: 'home', label: 'home.title', home: '/home', prefix: '/home', adminOnly: false, Nav: NavSlot },
  { id: 'files', label: 'app.files', home: '/files', prefix: '/files', adminOnly: false, Nav: FilesNav, Search: FilesSearch, Contribute: FilesContribute, Extras: FilesExtras },
  { id: 'calendar', label: 'app.calendar', home: '/calendar', prefix: '/calendar', adminOnly: false, Nav: NavSlot },
  { id: 'chat', label: 'app.chat', home: '/chat', prefix: '/chat', adminOnly: false, Nav: NavSlot },
  { id: 'meet', label: 'app.meet', home: '/meet', prefix: '/meet', adminOnly: false, needsCalls: true, hidden: true, Nav: MeetNav },
  { id: 'contacts', label: 'app.contacts', home: '/contacts', prefix: '/contacts', adminOnly: false, Nav: NavSlot, Contribute: ContactsContribute },
  { id: 'wiki', label: 'app.wiki', home: '/wiki', prefix: '/wiki', adminOnly: false, Nav: NavSlot, Search: WikiSearch, Contribute: WikiCreate },
  { id: 'mail', label: 'app.mail', home: '/mail', prefix: '/mail', adminOnly: false, Nav: NavSlot },
  { id: 'projects', label: 'app.projects', home: '/projects', prefix: '/projects', adminOnly: false, Nav: NavSlot },
  { id: 'store', label: 'app.store', home: '/store', prefix: '/store', adminOnly: true, hasNoCreate: true, Nav: StoreNav, Search: StoreSearch },
  { id: 'admin', label: 'app.admin', home: '/admin', prefix: '/admin', adminOnly: true, Nav: AdminNav },
  { id: 'search', label: 'search.page.title', home: '/search/results', prefix: '/search', adminOnly: false, hidden: true, Nav: NavSlot },
  { id: 'account', label: 'app.account', home: '/account', prefix: '/account', adminOnly: false, Nav: AccountNav },
]

export function visibleApps(
  isAdmin: boolean,
  calls = false,
  disabled: readonly string[] = [],
  access?: AccessContextView,
): readonly SuiteApp[] {
  return APPS.filter(
    (app) =>
      app.hidden !== true &&
      (!app.adminOnly || isAdmin) &&
      (!app.needsCalls || calls) &&
      (isAdmin || !disabled.includes(app.id)) &&
      !accessStateFor(access, app.id).hidden,
  )
}

export function pluginSwitcherApps(
  plugins: readonly PluginNavItem[] | undefined,
  access?: AccessContextView,
): SwitcherApp[] {
  if (!plugins || plugins.length === 0) return []
  return plugins
    .filter((plugin) => !accessStateFor(access, plugin.id, 'plugin').hidden)
    .map((plugin) => {
      const state = accessStateFor(access, plugin.id, 'plugin')
      return {
        id: `plugin:${plugin.id}`,
        href: plugin.href,
        label: plugin.name,
        locked: state.locked ? (state.zoneLabel ?? state.requiredZone ?? 'VPN') : undefined,
        icon: plugin.iconUrl ? (
          <img src={plugin.iconUrl} alt="" width={24} height={24} className="size-6 object-contain" />
        ) : (
          <span className="inline-flex flex-none text-primary">
            <Icon icon={PuzzleIcon} size={24} />
          </span>
        ),
      }
    })
}

export function appForPath(path: string): SuiteApp {
  const match = APPS.filter((app) => path === app.prefix || path.startsWith(`${app.prefix}/`)).sort((a, b) => b.prefix.length - a.prefix.length)[0]
  return match ?? APPS[0] ?? { id: 'files', label: 'app.files', home: '/files', prefix: '/files', adminOnly: false, Nav: FilesNav }
}
