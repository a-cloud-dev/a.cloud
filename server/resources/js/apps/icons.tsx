import { Icon, type LucideIcon } from '@/ui/Icon'
import { cn } from '@/ui/cn'
import { FolderIcon, HouseIcon, SearchIcon, ShieldIcon, StoreIcon, UserCogIcon } from 'lucide-react'

export const APP_GLYPHS = { home: HouseIcon, files: FolderIcon, admin: ShieldIcon, account: UserCogIcon, search: SearchIcon, store: StoreIcon } as const satisfies Record<string, LucideIcon>

export type AppId = keyof typeof APP_GLYPHS

export function markUrl(): string {
  return '/favicon.svg?v=3'
}

const ASSET_ICONS: Partial<Record<AppId, string>> = {
  store: '/store-icon.svg',
}

export function AppIcon({ app, size = 24, className }: { app: AppId; size?: number; className?: string }) {
  const asset = ASSET_ICONS[app]
  if (asset) {
    return (
      <span className={cn('inline-flex flex-none items-center justify-center', className)}>
        <img src={asset} alt="" width={size} height={size} className="block object-contain" />
      </span>
    )
  }
  return (
    <span className={cn('inline-flex flex-none text-primary', className)}>
      <Icon icon={APP_GLYPHS[app]} size={size} />
    </span>
  )
}
