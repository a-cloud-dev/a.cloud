import { Link, router } from '@inertiajs/react'
import type { Crumb } from '@/types/api'
import { urls } from '@/http/url'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { useDropTarget } from '@/ui/hooks/dnd'
import { cn } from '@/ui/cn'
import { ArrowLeftIcon, ChevronDownIcon, ChevronRightIcon, FolderIcon } from 'lucide-react'

const VISIBLE_TAIL = 2

type Props = {
  crumbs: readonly Crumb[]
  rootLabel: string
  currentMenu: MenuEntry[]
  onDropEntries: (ids: readonly number[], folderId: number) => void
}

function CrumbLink({ crumb, href, label, onDropEntries }: { crumb: Crumb; href: string; label: string; onDropEntries: Props['onDropEntries'] }) {
  const drop = useDropTarget({ onEntries: (ids) => onDropEntries(ids, crumb.id) })
  return (
    <Link href={href} {...drop.bind} className={cn('truncate rounded-md px-2 py-1 text-xl font-medium tracking-tight text-muted-foreground no-underline hover:bg-accent hover:text-foreground', drop.isOver && 'ring-2 ring-primary')}>
      {label}
    </Link>
  )
}

export function Breadcrumbs({ crumbs, rootLabel, currentMenu, onDropEntries }: Props) {
  const t = useT()
  const current = crumbs[crumbs.length - 1]
  const ancestors = crumbs.slice(0, -1)
  const parent = ancestors[ancestors.length - 1]
  const hidden = ancestors.length > VISIBLE_TAIL ? ancestors.slice(0, ancestors.length - VISIBLE_TAIL) : []
  const shown = ancestors.slice(hidden.length)
  const rootId = crumbs[0]?.id
  const hrefOf = (crumb: Crumb) => (crumb.id === rootId ? '/files' : urls.folder(crumb.id))
  const hiddenMenu: MenuEntry[] = hidden.map((crumb) => ({ id: String(crumb.id), label: crumb.name, icon: FolderIcon, onSelect: () => router.visit(hrefOf(crumb)) }))
  const title = current ? (crumbs.length === 1 ? rootLabel : current.name) : ''
  return (
    <nav aria-label={t('files.breadcrumbs')} className={cn('flex min-w-0 items-center', parent ? 'sm:-ml-2' : '-ml-3')}>
      {parent ? (
        <div className="mr-1 sm:hidden">
          <IconButton icon={ArrowLeftIcon} label={t('common.back')} onClick={() => router.visit(hrefOf(parent))} />
        </div>
      ) : null}
      <div className={cn('min-w-0 items-center gap-0.5', parent ? 'hidden sm:flex' : 'flex')}>
        {hidden.length > 0 ? (
          <>
            <Menu trigger={<Button aria-label={t('files.moreFolders')}>…</Button>} entries={hiddenMenu} />
            <Icon icon={ChevronRightIcon} size={16} className="text-subtle" />
          </>
        ) : null}
        {shown.map((crumb) => (
          <span key={crumb.id} className="flex min-w-0 items-center gap-0.5">
            <CrumbLink crumb={crumb} href={hrefOf(crumb)} label={crumb.id === rootId ? rootLabel : crumb.name} onDropEntries={onDropEntries} />
            <Icon icon={ChevronRightIcon} size={16} className="text-subtle" />
          </span>
        ))}
        {current ? (
          <Menu
            trigger={
              <Button variant="quiet" aria-current="page" endIcon={ChevronDownIcon}>
                <span className="max-w-60 truncate text-xl font-semibold tracking-tight">{title}</span>
              </Button>
            }
            entries={currentMenu}
          />
        ) : null}
      </div>
      {parent ? <span className="truncate text-xl font-semibold tracking-tight sm:hidden">{title}</span> : null}
    </nav>
  )
}
