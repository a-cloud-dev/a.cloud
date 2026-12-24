import { lazyView } from '@/ui/lazyView'

export { AdminNav } from './AdminNav'
export type { Data as PermissionsData } from './permissions/model'

export const HomeView = lazyView(() => import('./HomeView').then((m) => m.HomeView))
export const UsersView = lazyView(() => import('./UsersView').then((m) => m.UsersView))
export const GroupsView = lazyView(() => import('./GroupsView').then((m) => m.GroupsView))
export const GroupDetail = lazyView(() => import('./GroupView').then((m) => m.GroupDetail))
export const TeamFoldersView = lazyView(() => import('./TeamFoldersView').then((m) => m.TeamFoldersView))
export const PermissionsView = lazyView(() => import('./permissions/PermissionsView').then((m) => m.PermissionsView))
export const SendingView = lazyView(() => import('./sending/SendingView').then((m) => m.SendingView))
export const SearchView = lazyView(() => import('./search/SearchView').then((m) => m.SearchView))
export const AiSettingsView = lazyView(() => import('./ai/AiSettingsView').then((m) => m.AiSettingsView))
export const NetworkView = lazyView(() => import('./network/NetworkView').then((m) => m.NetworkView))
export const HealthView = lazyView(() => import('./health/HealthView').then((m) => m.HealthView))
export const SettingsView = lazyView(() => import('./settings/SettingsView').then((m) => m.SettingsView))
export const UserView = lazyView(() => import('./users/UserView').then((m) => m.UserView))
