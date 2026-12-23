import type { ReactElement } from 'react'
import { router } from '@inertiajs/react'
import { EllipsisIcon } from 'lucide-react'
import type { LucideIcon } from '@/ui/Icon'
import { StripItem, StripMore } from '@/ui/StripItem'

export type BottomItem = { href: string; icon: LucideIcon | ReactElement; label: string; active: boolean; count?: number; strong?: boolean }

const MOST = 5
const SLOT = 'h-full flex-1 basis-0 justify-start rounded-none pt-2 hover:bg-transparent aria-[current=page]:bg-transparent'

function More({ items }: { items: readonly BottomItem[] }) {
  const entries = items.map((item) => ({ id: item.href, label: item.count ? `${item.label}, ${item.count}` : item.label, icon: item.icon, onSelect: () => router.visit(item.href) }))
  return <StripMore icon={EllipsisIcon} entries={entries} active={items.some((item) => item.active)} strong={items.some((item) => Boolean(item.strong ?? item.count))} className={SLOT} />
}

export function BottomNav({ items, label }: { items: readonly BottomItem[]; label: string }) {
  const rest = items.slice(MOST)
  return (
    <nav aria-label={label} data-tw className="flex h-16 shrink-0 border-t border-border bg-sidebar pb-safe-bottom">
      {items.slice(0, MOST).map((item) => (
        <StripItem key={item.href} {...item} className={SLOT} />
      ))}
      {rest.length > 0 ? <More items={rest} /> : null}
    </nav>
  )
}
