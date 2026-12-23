import { Link } from '@inertiajs/react'
import { tabClass } from '../shadcn/tabs'
import { cn } from '../shadcn/utils'

export type TabLink = { id: string; label: string; href: string }

export function TabLinks({ tabs, active, label }: { tabs: readonly TabLink[]; active: string | null; label: string }) {
  return (
    <nav aria-label={label} className="scroll-thin -mb-px flex h-toolbar items-stretch gap-1 overflow-x-auto">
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
