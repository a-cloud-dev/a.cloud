import { usePage } from '@inertiajs/react'
import { CompassIcon, DatabaseIcon, PackageCheckIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { NavItem } from '@/ui/NavItem'
import { NavSection } from '@/ui/kit'

const sections = [
  { id: 'catalog', label: 'admin.store.tab.catalog', href: '/app-store', icon: CompassIcon },
  { id: 'installed', label: 'admin.store.tab.installed', href: '/app-store?view=installed', icon: PackageCheckIcon },
  { id: 'registries', label: 'admin.store.tab.registries', href: '/app-store?view=registries', icon: DatabaseIcon },
] as const

export function storeSection(url: string) {
  const view = new URL(url, 'http://local').searchParams.get('view')
  return sections.find((section) => section.id === view) ?? sections[0]
}

export function StoreNav({ compact = false }: { compact?: boolean }) {
  const t = useT()
  const active = storeSection(usePage().url).id
  return (
    <nav aria-label={t('admin.store.title')} className={compact ? 'mb-4 lg:hidden' : undefined}>
      <NavSection>
        <div className={compact ? 'grid grid-cols-3 gap-1 border-b border-border pb-2' : undefined}>
        {sections.map((section) => (
          <NavItem key={section.id} href={section.href} icon={section.icon} label={t(section.label)} active={section.id === active} prefetch={false} />
        ))}
        </div>
      </NavSection>
    </nav>
  )
}
