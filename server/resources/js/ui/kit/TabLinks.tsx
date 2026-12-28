import { Link } from '@inertiajs/react'
import { useTabInSight } from '../hooks/useTabInSight'
import { FADES_ON, useScrollReach } from '../hooks/useScrollReach'
import { tabClass } from '../shadcn/tabs'
import { cn } from '../shadcn/utils'

type TabLink = { id: string; label: string; href: string }

export function TabLinks({ tabs, active, label }: { tabs: readonly TabLink[]; active: string | null; label: string }) {
  const { ref, reach } = useScrollReach<HTMLElement>(tabs.length)
  useTabInSight(ref, `${active} ${JSON.stringify(tabs)}`)
  return (
    <nav ref={ref} data-slot="tabs" aria-label={label} className={cn('scroll-thin -mb-px flex h-toolbar items-stretch gap-1 overflow-x-auto', reach.forward && FADES_ON)}>
      {tabs.map((tab) => (
        <Link
          key={tab.id}
          href={tab.href}
          aria-current={tab.id === active ? 'page' : undefined}
          className={cn(tabClass, 'no-underline')}
        >
          {tab.label}
        </Link>
      ))}
    </nav>
  )
}
