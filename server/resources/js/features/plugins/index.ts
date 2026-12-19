import { lazyView } from '@/ui/lazyView'

export const ShopPage = lazyView(() => import('./ShopPage').then((m) => m.ShopPage))
export const PluginAppPage = lazyView(() => import('./PluginAppPage').then((m) => m.PluginAppPage))
export const PluginEditorPage = lazyView(() => import('./PluginEditorPage').then((m) => m.PluginEditorPage))
export const PluginPublicPage = lazyView(() => import('./PluginAppPage').then((m) => m.PluginPublicPage))
