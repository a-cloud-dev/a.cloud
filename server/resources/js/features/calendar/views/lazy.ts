import { lazyView } from '@/ui/lazyView'

export const SettingsDialog = lazyView(() => import('../ui/SettingsDialog').then((m) => m.SettingsDialog), null)
export const FindTimePanel = lazyView(() => import('../ui/FindTimePanel').then((m) => m.FindTimePanel), null)
export const YearView = lazyView(() => import('./YearView').then((m) => m.YearView), null)
export const PageDialogs = lazyView(() => import('./PageDialogs').then((m) => m.PageDialogs), null)
