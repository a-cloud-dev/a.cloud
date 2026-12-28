import { Link } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Fragment } from 'react'
import { ChevronRightIcon, MoreHorizontalIcon } from 'lucide-react'
import { IconButton } from './Button'
import { useIsPhone } from './hooks/useMediaQuery'
import { Menu, type MenuEntry } from './Menu'

type Crumb = { id: string; label: string; href?: string; open?: () => void }

const HEAD = 1
const TAIL = 2

function useFolded(items: readonly Crumb[], isFolding: boolean): (Crumb | Crumb[])[] {
  const phone = useIsPhone()
  const head = phone ? 0 : HEAD
  const tail = phone ? 1 : TAIL
  if (!isFolding || items.length <= (phone ? 1 : head + tail)) return [...items]
  return [...items.slice(0, head), items.slice(head, items.length - tail), ...items.slice(items.length - tail)]
}

function Folded({ items, onOpen }: { items: Crumb[]; onOpen: (href: string) => void }) {
  const t = useT()
  const entries: MenuEntry[] = items.map((item) => ({ id: item.id, label: item.label, disabled: item.href === undefined && item.open === undefined, onSelect: () => (item.href === undefined ? item.open?.() : onOpen(item.href)) }))
  return <Menu trigger={<IconButton small tip={false} icon={MoreHorizontalIcon} label={t('plugin.crumbs.more')} />} entries={entries} />
}

export function Crumbs({ items, label, onOpen }: { items: readonly Crumb[]; label: string; onOpen?: (href: string) => void }) {
  const shown = useFolded(items, onOpen !== undefined)
  return (
    <nav aria-label={label} data-slot="crumbs" className="min-w-0 flex-1">
      <ol className="m-0 flex list-none items-center p-0 gap-1 text-sm text-muted-foreground">
        {shown.map((item, index) => (
          <Fragment key={Array.isArray(item) ? 'folded' : item.id}>
            {index > 0 ? <ChevronRightIcon aria-hidden className="size-3.5 shrink-0 text-subtle" /> : null}
            {Array.isArray(item) ? (
              <li className="shrink-0">{onOpen ? <Folded items={item} onOpen={onOpen} /> : null}</li>
            ) : (
              <li aria-current={index === shown.length - 1 ? 'page' : undefined} className={index === shown.length - 1 ? 'min-w-0 truncate text-foreground' : 'min-w-0 max-w-48 truncate'}>
                {item.href ? (
                  <Link href={item.href} className="rounded-sm no-underline outline-none hover:text-foreground hover:underline focus-visible:ring-2 focus-visible:ring-ring/40">
                    {item.label}
                  </Link>
                ) : item.open ? (
                  <button type="button" onClick={item.open} className="max-w-full cursor-pointer truncate rounded-sm border-0 bg-transparent p-0 text-muted-foreground outline-none hover:text-foreground hover:underline focus-visible:ring-2 focus-visible:ring-ring/40">
                    {item.label}
                  </button>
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
