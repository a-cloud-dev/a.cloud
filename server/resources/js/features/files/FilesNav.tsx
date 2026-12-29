import { usePage } from '@inertiajs/react'
import type { Crumb, FileEntry, Me } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { NavItem } from '@/ui/NavItem'
import { ProgressBar } from '@/ui/ProgressBar'
import { Icon } from '@/ui/Icon'
import { useDropTarget } from '@/ui/hooks/dnd'
import { moveEntries, trashEntries } from './fileVisits'
import { rowsOf } from './propsPatch'
import { ClockIcon, CloudIcon, HardDriveIcon, HouseIcon, StarIcon, Trash2Icon, UsersIcon } from 'lucide-react'

type PageProps = { folder?: FileEntry; crumbs?: Crumb[]; entries?: unknown; me: Me | null }

function pick(ids: readonly number[], pool: readonly FileEntry[]): FileEntry[] {
  return pool.filter((entry) => ids.includes(entry.id))
}

export function FilesNav() {
  const t = useT()
  const { url, props } = usePage<PageProps>()
  const path = new URL(url, 'http://local').pathname
  const pool = rowsOf(props.entries) ?? []
  const rootId = props.crumbs?.[0]?.id ?? null
  const fromParent = props.folder?.id ?? null
  const rootDrop = useDropTarget({
    enabled: rootId !== null && fromParent !== null && rootId !== fromParent,
    onEntries: (ids) => {
      if (rootId !== null && fromParent !== null) moveEntries(pick(ids, pool), fromParent, { id: rootId, name: t('nav.myFiles'), owner: props.me?.id })
    },
  })
  const trashDrop = useDropTarget({ onEntries: (ids) => trashEntries(pick(ids, pool)) })
  const isMine = path === '/files' || path.startsWith('/files/folders')
  return (
    <nav aria-label={t('nav.files')} className="flex flex-col gap-0.5">
      <NavItem href="/files/home" icon={HouseIcon} label={t('nav.home')} active={path === '/files/home'} />
      <NavItem href="/files" icon={HardDriveIcon} label={t('nav.myFiles')} active={isMine} drop={rootDrop} />
      <NavItem href="/files/shared" icon={UsersIcon} label={t('nav.shared')} active={path === '/files/shared'} />
      <NavItem href="/files/recent" icon={ClockIcon} label={t('nav.recent')} active={path === '/files/recent'} />
      <NavItem href="/files/starred" icon={StarIcon} label={t('nav.starred')} active={path === '/files/starred'} />
      <div className="h-3" role="separator" />
      <NavItem href="/files/trash" icon={Trash2Icon} label={t('nav.trash')} active={path === '/files/trash'} drop={trashDrop} />
      {props.me ? <StorageMeter me={props.me} /> : null}
    </nav>
  )
}

function StorageMeter({ me }: { me: Me }) {
  const t = useT()
  const format = useFormat()
  const { used, quota } = me.usage
  const fraction = quota ? used / quota : 0
  return (
    <section aria-label={t('nav.storage')} className="mt-4 flex flex-col gap-2 border-t border-border px-2 pt-4">
      <div className="flex items-center gap-2 text-sm text-muted-foreground">
        <Icon icon={CloudIcon} size={16} />
        {t('nav.storage')}
      </div>
      {quota ? <ProgressBar value={fraction} tone="meter" label={t('nav.storage')} /> : null}
      <p className="text-xs text-muted-foreground">{quota ? t('nav.storageUsedOf', { used: format.bytes(used), quota: format.bytes(quota) }) : t('nav.storageUsed', { used: format.bytes(used) })}</p>
    </section>
  )
}
