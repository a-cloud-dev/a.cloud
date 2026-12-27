import { lazyView } from '@/ui/lazyView'

export const GettingReady = lazyView(() => import('./GettingReady').then((module) => module.GettingReady), null)
export const CannotRun = lazyView(() => import('./CannotRun').then((module) => module.CannotRun), null)
export const Unopened = lazyView(() => import('./Unopened').then((module) => module.Unopened), null)
