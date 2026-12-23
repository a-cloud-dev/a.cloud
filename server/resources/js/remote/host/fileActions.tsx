import { useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import type { FileEntry } from '@/types/api'
import { VersionList } from '@/features/files'
import { ShareDialog } from '@/features/share'
import { httpApi } from '@/http/client'
import { triggerDownload } from '@/http/download'
import { urls } from '@/http/url'
import { useT, type MessageKey } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { NameField } from '@/ui/NameField'
import { Menu } from '@/ui/Menu'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { notifyError } from '@/ui/hooks/snackbar'
import { DownloadIcon, HistoryIcon, PenLineIcon, UserPlusIcon } from 'lucide-react'
import type { Session } from './session.ts'

type Action = PropsOf<'FileActions'>['actions'][number]
type Opened = { action: Exclude<Action, 'download'>; entry: FileEntry }

const KINDS: Record<Action, { label: MessageKey; icon: typeof DownloadIcon; allowed: (entry: FileEntry) => boolean }> = {
  share: { label: 'files.action.share', icon: UserPlusIcon, allowed: (entry) => entry.canShare },
  versions: { label: 'details.tab.versions', icon: HistoryIcon, allowed: (entry) => !entry.isDir },
  rename: { label: 'files.action.rename', icon: PenLineIcon, allowed: (entry) => entry.canEdit && !entry.isMount },
  download: { label: 'files.action.download', icon: DownloadIcon, allowed: (entry) => !entry.isDir },
}

export function RemoteFileActions({ session, props }: { session: Session; props: PropsOf<'FileActions'> }) {
  return /^\d{1,15}$/.test(props.node) ? <Actions key={props.node} plugin={session.plugin.id} node={Number(props.node)} actions={props.actions} /> : null
}

function Actions({ plugin, node, actions }: { plugin: string; node: number; actions: readonly Action[] }) {
  const t = useT()
  const [opened, setOpened] = useState<Opened | null>(null)
  const [changes, setChanges] = useState(0)
  const entry = useAsyncResult<FileEntry | null>(`${plugin}:${node}:${changes}`, () => httpApi.givenFile(plugin, node).catch(() => null), null, 0)
  const offered = entry ? [...new Set(actions)].filter((action) => KINDS[action].allowed(entry)) : []
  const again = () => setChanges((count) => count + 1)

  const run = async (action: Action) => {
    const fresh = await httpApi.givenFile(plugin, node).catch(() => null)
    if (!fresh || !KINDS[action].allowed(fresh)) {
      notifyError(t('plugin.file.gone'))
      return again()
    }
    if (action === 'download') triggerDownload(urls.content(fresh.id, true), fresh.name)
    else setOpened({ action, entry: fresh })
  }
  const close = () => {
    setOpened(null)
    again()
  }
  const rename = (name: string) => httpApi.renameGivenFile(plugin, node, name).then(close, (failure: unknown) => failureText(t, failure))
  const restore = (version: number, done: () => void) =>
    void httpApi.restoreGivenVersion(plugin, node, version).then(done, (failure: unknown) => notifyError(failureText(t, failure)))

  if (offered.length === 0 && !opened) return null
  return (
    <>
      <Menu
        trigger={<Button variant="outlined">{t('plugin.file.actions')}</Button>}
        entries={offered.map((action) => ({ id: action, label: t(KINDS[action].label), icon: KINDS[action].icon, onSelect: () => void run(action) }))}
      />
      {opened?.action === 'share' ? <ShareDialog entry={opened.entry} onClose={close} /> : null}
      {opened && opened.action !== 'share' ? (
        <Dialog open onOpenChange={(open) => !open && close()} title={opened.entry.name}>
          {opened.action === 'versions' ? (
            <VersionList entry={opened.entry} restore={restore} />
          ) : (
            <NameField label={t('files.rename.label')} initial={opened.entry.name} saveLabel={t('common.save')} cancelLabel={t('common.cancel')} onSave={rename} onCancel={close} />
          )}
        </Dialog>
      ) : null}
    </>
  )
}
