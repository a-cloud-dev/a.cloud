import { useState } from 'react'
import { router } from '@inertiajs/react'
import { ClockIcon, DownloadIcon, LinkIcon, UserPlusIcon, UsersRoundIcon, XIcon } from 'lucide-react'
import type { FileEntry, FileVersion, ShareView } from '@/types/api'
import { httpApi } from '@/http/client'
import { urls } from '@/http/url'
import { tNow, useFormat, useT } from '@/i18n'
import { AccessSentence } from '@/features/share'
import { Avatar } from '@/ui/Avatar'
import { Button, IconButton, IconLink } from '@/ui/Button'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Icon } from '@/ui/Icon'
import { Skeleton } from '@/ui/Skeleton'
import { Properties, Property } from '@/ui/kit'
import { PanelTabs } from '@/ui/PanelTabs'
import { ResizablePane } from '@/ui/ResizablePane'
import { fileKind } from '@/ui/fileKind'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { notify } from '@/ui/hooks/snackbar'
import { ActivityTab } from './ActivityTab'
import { CommentsTab } from './CommentsTab'
import { isPanel, type Panel } from './viewState'
import { Thumbnail } from '@/ui/Thumbnail'

type Props = {
  entry: FileEntry
  tab: Panel
  onTab: (tab: Panel) => void
  onClose: () => void
  onShare: (entry: FileEntry) => void
}


function DetailsTab({ entry }: { entry: FileEntry }) {
  const t = useT()
  const format = useFormat()
  const kind = fileKind(entry.mime, entry.name, entry.isDir)
  const [broken, setBroken] = useState(false)
  return (
    <>
      <div className="mb-4 grid h-40 place-items-center overflow-hidden rounded-lg bg-muted">
        {entry.hasThumbnail && !entry.isDir && !broken ? (
          <Thumbnail src={urls.thumbnail(entry, 1024)} onError={() => setBroken(true)} />
        ) : (
          <FileTypeIcon mime={entry.mime} name={entry.name} isDir={entry.isDir} size={72} shared={entry.isShared} />
        )}
      </div>
      <AccessSentence entry={entry} />
      <div className="mt-4">
        <Properties>
          <Property label={t('details.type')}>{t(`kind.${kind}`)}</Property>
          {entry.isDir ? null : <Property label={t('details.size')}>{format.bytes(entry.size)}</Property>}
          <Property label={t('details.owner')}>{entry.owner.displayName}</Property>
          <Property label={t('details.modified')}>{entry.modifiedBy ? t('files.modifiedBy', { when: format.dateTime(entry.modifiedAt), name: entry.modifiedBy.displayName }) : format.dateTime(entry.modifiedAt)}</Property>
          <Property label={t('details.created')}>{format.dateTime(entry.createdAt)}</Property>
        </Properties>
      </div>
    </>
  )
}

function VersionsTab({ entry }: { entry: FileEntry }) {
  const t = useT()
  const format = useFormat()
  const [reloads, setReloads] = useState(0)
  const versions = useAsyncResult<FileVersion[] | null>(`${entry.id}:${reloads}`, () => httpApi.versions(entry.id), null, 0)
  if (versions === null) return <Skeleton className="h-24" />
  if (versions.length === 0) return <p className="text-sm text-muted-foreground">{t('details.versions.none')}</p>
  const restore = (id: number) =>
    router.post(`/versions/${id}/restore`, {}, {
      preserveScroll: true,
      preserveState: true,
      only: ['folder', 'crumbs', 'entries', 'me'],
      reset: ['entries'],
      onSuccess: () => {
        setReloads((count) => count + 1)
        notify(tNow('details.versions.restored'))
      },
    })
  return (
    <ul className="p-0">
      {versions.map((version, index) => (
        <li key={version.id} className="flex h-12 items-center gap-3">
          <span className="inline-flex text-subtle"><Icon icon={ClockIcon} size={20} /></span>
          <div className="min-w-0 flex-1">
            <p className="truncate text-sm">{format.dateTime(version.modifiedAt)}</p>
            <p className="truncate text-xs text-muted-foreground">{index === 0 ? t('details.versions.current') : format.bytes(version.size)}</p>
          </div>
          {index > 0 ? <IconLink icon={DownloadIcon} label={t('files.action.download')} href={`/versions/${version.id}/content`} download /> : null}
          {index > 0 && entry.canEdit ? <Button compact onClick={() => restore(version.id)}>{t('details.versions.restore')}</Button> : null}
        </li>
      ))}
    </ul>
  )
}

function AccessTab({ entry, onShare }: { entry: FileEntry; onShare: (entry: FileEntry) => void }) {
  const t = useT()
  const shares = useAsyncResult<ShareView[] | null>(String(entry.id), () => httpApi.shares(entry.id), null, 0)
  return (
    <>
      <ul className="p-0">
        <li className="flex h-12 items-center gap-3">
          <Avatar name={entry.owner.displayName} id={entry.owner.id} size={32} />
          <div className="min-w-0">
            <p className="truncate text-sm">{entry.owner.displayName}</p>
            <p className="text-xs text-muted-foreground">{t('share.owner')}</p>
          </div>
        </li>
        {(shares ?? []).map((share) => (
          <li key={share.id} className="flex h-12 items-center gap-3">
            {share.grantee.kind === 'user' ? (
              <Avatar name={share.grantee.person.displayName} id={share.grantee.person.id} size={32} />
            ) : (
              <span className="grid size-8 place-items-center rounded-full bg-muted text-muted-foreground">
                <Icon icon={share.grantee.kind === 'group' ? UsersRoundIcon : LinkIcon} size={18} />
              </span>
            )}
            <div className="min-w-0">
              <p className="truncate text-sm">{share.grantee.kind === 'user' ? share.grantee.person.displayName : share.grantee.kind === 'group' ? share.grantee.name : t('share.anyoneWithLink')}</p>
              <p className="text-xs text-muted-foreground">{share.role === 'editor' ? t('share.role.editor') : t('share.role.viewer')}</p>
            </div>
          </li>
        ))}
      </ul>
      {entry.canShare ? (
        <div className="mt-4">
          <Button variant="outlined" icon={UserPlusIcon} onClick={() => onShare(entry)}>
            {t('details.manageAccess')}
          </Button>
        </div>
      ) : null}
    </>
  )
}

export function DetailsPanel({ entry, tab, onTab, onClose, onShare }: Props) {
  const t = useT()
  const tabs: readonly Panel[] = entry.isDir ? ['details', 'comments', 'activity', 'access'] : ['details', 'versions', 'comments', 'activity', 'access']
  const active = tabs.includes(tab) ? tab : 'details'
  return (
    <ResizablePane storageKey="files-details" side="right" defaultWidth={480} minWidth={280} maxWidth={640} aria-label={t('files.action.details')} className="border-l border-border bg-background">
      <header className="flex items-center gap-2 py-2 pr-2 pl-4">
        <FileTypeIcon mime={entry.mime} name={entry.name} isDir={entry.isDir} size={20} />
        <h2 title={entry.name} className="min-w-0 flex-1 truncate text-base font-semibold">{entry.name}</h2>
        <IconButton icon={XIcon} label={t('common.close')} onClick={onClose} />
      </header>
      <PanelTabs value={active} tabs={tabs.map((id) => ({ id, label: t(`details.tab.${id}`) }))} onChange={(next) => (isPanel(next) ? onTab(next) : undefined)} />
      <div role="tabpanel" className="scroll-thin min-h-0 flex-1 overflow-y-auto p-4">
        {active === 'details' ? <DetailsTab entry={entry} /> : null}
        {active === 'versions' ? <VersionsTab key={entry.id} entry={entry} /> : null}
        {active === 'comments' ? <CommentsTab key={entry.id} entry={entry} /> : null}
        {active === 'activity' ? <ActivityTab key={entry.id} entry={entry} /> : null}
        {active === 'access' ? <AccessTab entry={entry} onShare={onShare} /> : null}
      </div>
    </ResizablePane>
  )
}
