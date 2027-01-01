import type { ComponentType } from 'react'
import { readyView } from '@/ui/readyView'

const files = () => import('@/features/files/shellParts')
const store = () => import('@/features/store/shellParts')

const filesNav = readyView(() => files().then((parts): ComponentType => parts.FilesNav))
const filesSearch = readyView(() => files().then((parts): ComponentType => parts.SearchBox))
const filesNew = readyView(() => files().then((parts): ComponentType => parts.NewMenu))
const storeNav = readyView(() => store().then((parts): ComponentType => parts.StoreNav))
const storeSearch = readyView(() => store().then((parts): ComponentType => parts.StoreSearch))
const adminNav = readyView(() => import('@/features/admin/light').then((parts): ComponentType => parts.AdminNav))
const accountNav = readyView(() => import('@/features/account/light').then((parts): ComponentType => parts.AccountNav))

export const FilesNav = filesNav.View
export const FilesSearch = filesSearch.View
export const FilesNew = filesNew.View
export const StoreNav = storeNav.View
export const StoreSearch = storeSearch.View
export const AdminNav = adminNav.View
export const AccountNav = accountNav.View

const BESIDE_PAGES = new Map([
  ['files', [filesNav, filesSearch, filesNew]],
  ['store', [storeNav, storeSearch]],
  ['admin', [adminNav]],
  ['account', [accountNav]],
])

export async function prepareMenu(page: string): Promise<void> {
  const parts = BESIDE_PAGES.get(page.split('/')[0] ?? '') ?? []
  await Promise.allSettled(parts.map((part) => part.prepare()))
}
