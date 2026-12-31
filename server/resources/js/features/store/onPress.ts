import { lazyView } from '@/ui/lazyView'

const tabs = () => import('./tabParts')

export const AppKeys = lazyView(() => tabs().then((parts) => parts.AppKeys))
export const AppServers = lazyView(() => tabs().then((parts) => parts.AppServers))
export const AppSettings = lazyView(() => tabs().then((parts) => parts.AppSettings))
export const EmergencyDialog = lazyView(() => tabs().then((parts) => parts.EmergencyDialog), null)
export const OwnKeys = lazyView(() => tabs().then((parts) => parts.OwnKeys), null)
export const RemoveAppDialog = lazyView(() => import('./RemoveAppDialog').then((module) => module.RemoveAppDialog), null)
