import { lazyView } from '@/ui/lazyView'

export { AccountNav } from './AccountNav'
export { AccountPage } from './AccountPage'

export const ProfileView = lazyView(() => import('./ProfileView').then((m) => m.ProfileView))
export const SecurityView = lazyView(() => import('./SecurityView').then((m) => m.SecurityView))
export const AgentsView = lazyView(() => import('./AgentsView').then((m) => m.AgentsView))
export const AppsView = lazyView(() => import('./AppsView').then((m) => m.AppsView))
export const AppFilesView = lazyView(() => import('./AppFilesView').then((m) => m.AppFilesView))
export const NotificationsView = lazyView(() => import('./NotificationsView').then((m) => m.NotificationsView))
