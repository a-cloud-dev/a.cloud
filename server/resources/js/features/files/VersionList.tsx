import { useState, type ReactNode } from 'react'
import { ClockIcon, DownloadIcon } from 'lucide-react'
import type { FileEntry, FileVersion } from '@/types/api'
import { httpApi } from '@/http/client'
import { tNow, useFormat, useT } from '@/i18n'
import { Button, IconLink } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { Skeleton } from '@/ui/Skeleton'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { notify } from '@/ui/hooks/snackbar'

type Props = { entry: FileEntry; restore: (version: number, done: () => void) => void }

function VersionRow({ when, note, children }: { when: string; note: string; children?: ReactNode }) {
  return (
    <li className="flex h-12 items-center gap-3">
      <span className="inline-flex text-subtle"><Icon icon={ClockIcon} size={20} /></span>
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm">{when}</p>
        <p className="truncate text-xs text-muted-foreground">{note}</p>
      </div>
      {children}
    </li>
  )
}

export default function VersionList({ entry, restore }: Props) {
  const t = useT()
  const format = useFormat()
  const [reloads, setReloads] = useState(0)
  const versions = useAsyncResult<FileVersion[] | null>(`${entry.id}:${reloads}`, () => httpApi.versions(entry.id), null, 0)
  if (versions === null) return <Skeleton className="h-24" />
  if (versions.length === 0) return <p className="text-sm text-muted-foreground">{t('details.versions.none')}</p>
  const restored = () => {
    setReloads((count) => count + 1)
    notify(tNow('details.versions.restored'))
  }
  return (
    <ul className="p-0">
      <VersionRow when={format.dateTime(entry.modifiedAt)} note={t('details.versions.current')} />
      {versions.map((version) => (
        <VersionRow key={version.id} when={format.dateTime(version.modifiedAt)} note={format.bytes(version.size)}>
          <IconLink icon={DownloadIcon} label={t('files.action.download')} href={`/versions/${version.id}/content`} download />
          {entry.canEdit ? <Button compact onClick={() => restore(version.id, restored)}>{t('details.versions.restore')}</Button> : null}
        </VersionRow>
      ))}
    </ul>
  )
}
