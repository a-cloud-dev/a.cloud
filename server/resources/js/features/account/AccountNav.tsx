import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { NavItem } from '@/ui/NavItem'
import { BellIcon, CodeIcon, FolderKeyIcon, MonitorIcon, MonitorSmartphoneIcon, ShieldIcon, UserIcon } from 'lucide-react'

export function AccountNav() {
  const t = useT()
  const path = new URL(usePage().url, 'http://local').pathname
  return (
    <nav aria-label={t('app.account')} className="flex flex-col gap-0.5">
      <NavItem href="/account" icon={UserIcon} label={t('account.nav.profile')} active={path === '/account'} />
      <NavItem href="/account/notifications" icon={BellIcon} label={t('account.nav.notifications')} active={path === '/account/notifications'} />
      <NavItem href="/account/security" icon={ShieldIcon} label={t('account.nav.security')} active={path === '/account/security'} />
      <NavItem href="/account/sessions" icon={MonitorIcon} label={t('account.nav.sessions')} active={path === '/account/sessions'} />
      <NavItem href="/account/agents" icon={CodeIcon} label={t('account.nav.agents')} active={path === '/account/agents'} />
      <NavItem href="/account/app-files" icon={FolderKeyIcon} label={t('account.nav.appFiles')} active={path === '/account/app-files'} />
      <NavItem href="/account/apps" icon={MonitorSmartphoneIcon} label={t('account.nav.apps')} active={path === '/account/apps'} />
    </nav>
  )
}
