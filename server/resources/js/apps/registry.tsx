import { Suspense, lazy, type ComponentType } from 'react'
import type { Translator, MessageKey } from '@/i18n'
import type { BottomItem } from '@/features/shell'
import type { AccessContextView, InstalledApp } from '@/types/api'
import { accessStateFor } from '@/ui/useAccess'
import { NavSlot } from './NavSlot'
import type { AppId } from './icons'
import { HardDriveIcon, HouseIcon } from 'lucide-react'

export type SuiteApp = {
  id: AppId
  label: MessageKey
  home: string
  prefix: string
  adminOnly: boolean
  hidden?: boolean
  hasNoCreate?: boolean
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
const StoreNav = lazySlot(() => import('@/features/store/light').then((m) => ({ default: m.StoreNav })))
const StoreSearch = lazySlot(() => import('@/features/store/light').then((m) => ({ default: m.StoreSearch })))
const AdminNav = lazySlot(() => import('@/features/admin/light').then((m) => ({ default: m.AdminNav })))
const AccountNav = lazySlot(() => import('@/features/account/light').then((m) => ({ default: m.AccountNav })))

export function suiteBottom(path: string, t: Translator): BottomItem[] {
  return [
    { href: '/home', icon: HouseIcon, label: t('home.title'), active: path === '/home' },
    { href: '/files', icon: HardDriveIcon, label: t('app.files'), active: path.startsWith('/files') },
  ]
}

export const APPS: readonly SuiteApp[] = [
  { id: 'home', label: 'home.title', home: '/home', prefix: '/home', adminOnly: false, Nav: NavSlot },
  { id: 'files', label: 'app.files', home: '/files', prefix: '/files', adminOnly: false, Nav: FilesNav, Search: FilesSearch, Contribute: FilesContribute, Extras: FilesExtras },
  { id: 'store', label: 'app.store', home: '/store', prefix: '/store', adminOnly: true, hasNoCreate: true, Nav: StoreNav, Search: StoreSearch },
  { id: 'admin', label: 'app.admin', home: '/admin', prefix: '/admin', adminOnly: true, Nav: AdminNav },
  { id: 'search', label: 'search.page.title', home: '/search/results', prefix: '/search', adminOnly: false, hidden: true, Nav: NavSlot },
  { id: 'account', label: 'app.account', home: '/account', prefix: '/account', adminOnly: false, Nav: AccountNav },
]

const NOTIFYING_ONLY: Record<string, MessageKey | undefined> = {
  calendar: 'app.calendar',
  chat: 'app.chat',
  mail: 'app.mail',
}

export function appLabel(id: string, t: Translator, installed: readonly InstalledApp[]): string {
  const key = APPS.find((entry) => entry.id === id)?.label ?? NOTIFYING_ONLY[id]
  return key ? t(key) : (installed.find((app) => app.id === id)?.name ?? id)
}

export function visibleApps(isAdmin: boolean, access?: AccessContextView): readonly SuiteApp[] {
  return APPS.filter((app) => app.hidden !== true && (!app.adminOnly || isAdmin) && !accessStateFor(access, app.id).hidden)
}

export function appForPath(path: string): SuiteApp {
  const match = APPS.filter((app) => path === app.prefix || path.startsWith(`${app.prefix}/`)).sort((a, b) => b.prefix.length - a.prefix.length)[0]
  return match ?? APPS[0] ?? { id: 'files', label: 'app.files', home: '/files', prefix: '/files', adminOnly: false, Nav: FilesNav }
}
