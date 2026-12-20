import { Icon, type LucideIcon } from '@/ui/Icon'
import { cn } from '@/ui/cn'
import { BlocksIcon, CalendarDaysIcon, FileTextIcon, FolderIcon, HouseIcon, LayoutDashboardIcon, MailIcon, SearchIcon, ShieldIcon, UserCogIcon, UsersIcon, MessagesSquareIcon, VideoIcon } from 'lucide-react'

export const APP_GLYPHS = { home: HouseIcon, files: FolderIcon, calendar: CalendarDaysIcon, contacts: UsersIcon, meet: VideoIcon, chat: MessagesSquareIcon, wiki: FileTextIcon, projects: LayoutDashboardIcon, mail: MailIcon, store: BlocksIcon, admin: ShieldIcon, account: UserCogIcon, search: SearchIcon } as const satisfies Record<string, LucideIcon>

export type AppId = keyof typeof APP_GLYPHS

export function markUrl(): string {
  return '/favicon.svg?v=3'
}

const SUITE_PLUGIN_ICONS: Partial<Record<AppId, string>> = {
  wiki: '/suite-plugins/wiki/assets/icon.svg',
  projects: '/suite-plugins/projects/assets/icon.svg',
}

export function AppIcon({ app, size = 24, className }: { app: AppId; size?: number; className?: string }) {
  const asset = SUITE_PLUGIN_ICONS[app]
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
