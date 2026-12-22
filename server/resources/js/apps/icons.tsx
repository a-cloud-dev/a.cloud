import { Icon, type LucideIcon } from '@/ui/Icon'
import { cn } from '@/ui/cn'
import { FolderIcon, HouseIcon, PuzzleIcon, SearchIcon, ShieldIcon, StoreIcon, UserCogIcon } from 'lucide-react'

export const APP_GLYPHS = { home: HouseIcon, files: FolderIcon, admin: ShieldIcon, account: UserCogIcon, search: SearchIcon, store: StoreIcon } as const satisfies Record<string, LucideIcon>

export type AppId = keyof typeof APP_GLYPHS

export function markUrl(): string {
  return '/favicon.svg?v=3'
}

const ASSET_ICONS: Partial<Record<AppId, string>> = {
  store: '/store-icon.svg',
}

export function AppLogo({ src, size = 24, className }: { src: string | null | undefined; size?: number; className?: string }) {
  return (
    <span className={cn('inline-flex flex-none items-center justify-center', !src && 'text-primary', className)}>
      {src ? <img src={src} alt="" width={size} height={size} className="block object-contain" style={{ width: size, height: size }} /> : <Icon icon={PuzzleIcon} size={size} />}
    </span>
  )
}

export function AppIcon({ app, size = 24, className }: { app: AppId; size?: number; className?: string }) {
  const asset = ASSET_ICONS[app]
  if (asset) return <AppLogo src={asset} size={size} className={className} />
  return (
    <span className={cn('inline-flex flex-none text-primary', className)}>
      <Icon icon={APP_GLYPHS[app]} size={size} />
    </span>
  )
}
