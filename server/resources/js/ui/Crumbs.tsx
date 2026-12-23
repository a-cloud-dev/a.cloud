import { Link } from '@inertiajs/react'
import { Fragment } from 'react'
import { ChevronRightIcon, MoreHorizontalIcon } from 'lucide-react'
import { IconButton } from './Button'
import { useIsPhone } from './hooks/useMediaQuery'
import { Menu, type MenuEntry } from './Menu'

export type Crumb = { id: string; label: string; href?: string }

type More = { label: string; onOpen: (href: string) => void }

const HEAD = 1
const TAIL = 2

function useFolded(items: readonly Crumb[], more: More | undefined): (Crumb | Crumb[])[] {
  const phone = useIsPhone()
  const head = phone ? 0 : HEAD
  const tail = phone ? 1 : TAIL
  if (!more || items.length <= (phone ? 1 : head + tail)) return [...items]
  return [...items.slice(0, head), items.slice(head, items.length - tail), ...items.slice(items.length - tail)]
}

function Folded({ items, more }: { items: Crumb[]; more: More }) {
  const entries: MenuEntry[] = items.map((item) => ({ id: item.id, label: item.label, disabled: item.href === undefined, onSelect: () => (item.href === undefined ? undefined : more.onOpen(item.href)) }))
  return <Menu trigger={<IconButton small tip={false} icon={MoreHorizontalIcon} label={more.label} />} entries={entries} />
}

export function Crumbs({ items, label, more }: { items: readonly Crumb[]; label: string; more?: More }) {
  const shown = useFolded(items, more)
  return (
    <nav aria-label={label} data-slot="crumbs" className="min-w-0 flex-1">
      <ol className="m-0 flex list-none items-center p-0 gap-1 text-sm text-muted-foreground">
        {shown.map((item, index) => (
          <Fragment key={Array.isArray(item) ? 'folded' : item.id}>
            {index > 0 ? <ChevronRightIcon aria-hidden className="size-3.5 shrink-0 text-subtle" /> : null}
            {Array.isArray(item) ? (
              <li className="shrink-0">{more ? <Folded items={item} more={more} /> : null}</li>
            ) : (
              <li aria-current={index === shown.length - 1 ? 'page' : undefined} className={index === shown.length - 1 ? 'min-w-0 truncate text-foreground' : 'min-w-0 max-w-48 truncate'}>
                {item.href ? (
                  <Link href={item.href} className="rounded-sm no-underline outline-none hover:text-foreground hover:underline focus-visible:ring-2 focus-visible:ring-ring/40">
                    {item.label}
                  </Link>
                ) : (
                  item.label
                )}
              </li>
            )}
          </Fragment>
        ))}
      </ol>
    </nav>
  )
}
