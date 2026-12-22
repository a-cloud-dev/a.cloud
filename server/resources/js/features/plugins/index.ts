import { lazyView } from '@/ui/lazyView'

export const ShopPage = lazyView(() => import('./ShopPage').then((m) => m.ShopPage))
