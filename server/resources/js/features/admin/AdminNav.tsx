import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { NavItem } from '@/ui/NavItem'
import { NavSection } from '@/ui/kit'
import { adminPages } from './adminPages'

export function AdminNav() {
  const t = useT()
  const path = new URL(usePage().url, 'http://local').pathname
  return (
    <nav aria-label={t('app.admin')}>
      <NavSection>
        {adminPages.map((entry) => (
          <NavItem key={entry.href} href={entry.href} icon={entry.icon} label={t(entry.label)} active={entry.href === '/admin' ? path === '/admin' : path.startsWith(entry.owns ?? entry.href)} />
        ))}
      </NavSection>
    </nav>
  )
}
