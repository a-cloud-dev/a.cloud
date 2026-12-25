import { usePage } from '@inertiajs/react'
import { CircleCheckIcon, CompassIcon, RefreshCwIcon } from 'lucide-react'
import type { StoreAppView, StorePageView } from '@/types/api'
import { useT } from '@/i18n'
import { NavItem } from '@/ui/NavItem'
import { NavSection } from '@/ui/kit/NavSection'
import { category, categoryHref } from './categories'

type Props = { view?: StorePageView; app?: StoreAppView }

export function StoreNav() {
  const t = useT()
  const { url, props } = usePage<Props>()
  const found = props.view ?? props.app
  const query = new URL(url, 'http://local').searchParams
  const picked = query.get('category') ?? (props.app ? props.app.card.category : null)
  const section = props.view?.section ?? null
  const sections = [
    { id: 'discover', href: '/store', icon: CompassIcon, label: t('store.discover'), count: null },
    { id: 'installed', href: '/store?section=installed', icon: CircleCheckIcon, label: t('store.installed'), count: null },
    { id: 'updates', href: '/store?section=updates', icon: RefreshCwIcon, label: t('store.updates'), count: found?.updates ?? null },
  ]
  const categories = found?.categories ?? []
  return (
    <nav aria-label={t('app.store')}>
      <NavSection>
        {sections.map((entry) => (
          <NavItem key={entry.id} href={entry.href} icon={entry.icon} label={entry.label} count={entry.count} active={section === entry.id && picked === null} />
        ))}
      </NavSection>
      {categories.length > 0 && (
        <NavSection title={t('store.categories')}>
          {categories.map((id) => (
            <NavItem key={id} href={categoryHref(id)} {...category(t, id)} active={picked === id} />
          ))}
        </NavSection>
      )}
    </nav>
  )
}
