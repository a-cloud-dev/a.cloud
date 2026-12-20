import { cn } from '@/ui/cn'
import accountLogo from './logos/account.svg'
import adminLogo from './logos/admin.svg'
import calendarLogo from './logos/calendar.svg'
import chatLogo from './logos/chat.svg'
import contactsLogo from './logos/contacts.svg'
import filesLogo from './logos/files.svg'
import homeLogo from './logos/home.svg'
import mailLogo from './logos/mail.svg'
import meetLogo from './logos/meet.svg'
import searchLogo from './logos/search.svg'
import storeLogo from './logos/store.svg'

export function markUrl(): string {
  return '/favicon.svg?v=3'
}

export const APP_LOGOS = {
  account: accountLogo,
  admin: adminLogo,
  calendar: calendarLogo,
  chat: chatLogo,
  contacts: contactsLogo,
  files: filesLogo,
  home: homeLogo,
  mail: mailLogo,
  meet: meetLogo,
  projects: '/suite-plugins/projects/assets/icon.svg',
  search: searchLogo,
  store: storeLogo,
  wiki: '/suite-plugins/wiki/assets/icon.svg',
} as const

export type AppId = keyof typeof APP_LOGOS

const logoByApp = new Map<string, string>(Object.entries(APP_LOGOS))

export function appLogoUrl(id: string): string | undefined {
  return logoByApp.get(id)
}

export function pluginLogoUrl(id: string, provided?: string | null, builtin = false): string | undefined {
  return provided || (builtin ? appLogoUrl(id) : undefined)
}

function BrandImage({ src, size, className }: { src: string; size: number; className?: string }) {
  return (
    <img src={src} alt="" width={size} height={size} className={cn('block flex-none object-contain', className)} />
  )
}

export function AppIcon({ app, size = 24, className }: { app: AppId; size?: number; className?: string }) {
  return <BrandImage src={APP_LOGOS[app]} size={size} className={className} />
}

export function PluginLogo({
  id,
  name,
  iconUrl,
  builtin,
  size = 24,
  className,
}: { id: string; name: string; iconUrl?: string | null; builtin?: boolean; size?: number; className?: string }) {
  const logo = pluginLogoUrl(id, iconUrl, builtin)
  if (logo) return <BrandImage src={logo} size={size} className={className} />
  const initial = name.match(/[\p{L}\p{N}]/u)?.[0].toUpperCase() ?? '·'
  return (
    <span
      aria-hidden
      data-logo-kind="placeholder"
      className={cn('inline-grid flex-none place-items-center rounded-md bg-muted font-semibold leading-none text-muted-foreground', className)}
      style={{ width: size, height: size, fontSize: Math.round(size * 0.45) }}
    >
      {initial}
    </span>
  )
}
