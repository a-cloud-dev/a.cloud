import { usePage } from '@inertiajs/react'
import { useState, type ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import type { FileEntry } from '@/types/api'
import { trashEntries, VersionList } from '@/features/files'
import { ShareDialog } from '@/features/share'
import { httpApi } from '@/http/client'
import { triggerDownload } from '@/http/download'
import { urls } from '@/http/url'
import { useT, type MessageKey } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { SettledButton } from '@/ui/SettledButton'
import { NameField } from '@/ui/NameField'
import { Menu } from '@/ui/Menu'
import { MenuButton } from '@/ui/MenuButton'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { notifyFailure } from '@/ui/dom/signedOutNotice'
import { notifyError } from '@/ui/dom/snackbar'
import { closes } from '@/ui/closes'
import { DownloadIcon, HistoryIcon, PenLineIcon, UserPlusIcon, Trash2Icon } from 'lucide-react'
import type { PartProps } from './part.ts'

type Action = NonNullable<PropsOf<'FileActions'>['actions']>[number]
type Opened = { action: Exclude<Action, 'download'>; entry: FileEntry }

const KINDS: Record<Action, { label: MessageKey; icon: typeof DownloadIcon; allowed: (entry: FileEntry) => boolean }> = {
  share: { label: 'files.action.share', icon: UserPlusIcon, allowed: (entry) => entry.canShare },
  versions: { label: 'details.tab.versions', icon: HistoryIcon, allowed: (entry) => !entry.isDir },
  rename: { label: 'files.action.rename', icon: PenLineIcon, allowed: (entry) => entry.canEdit && !entry.isMount },
  download: { label: 'files.action.download', icon: DownloadIcon, allowed: (entry) => !entry.isDir },
  trash: { label: 'files.action.trash', icon: Trash2Icon, allowed: (entry) => entry.canDelete && !entry.isMount },
}

export function RemoteFileActions({ session, node: { props } }: PartProps<'FileActions'>) {
  return /^\d{1,15}$/.test(props.node) ? <Actions key={props.node} plugin={session.plugin.id} node={Number(props.node)} actions={props.only ? [props.only] : (props.actions ?? [])} plain={props.only !== undefined} /> : null
}

function Actions({ plugin, node, actions, plain }: { plugin: string; node: number; actions: readonly Action[]; plain: boolean }) {
  const t = useT()
  const { offered, run, opened } = useGivenFile(plugin, node, actions)
  if (offered.length === 0 && !opened) return null
  return (
    <>
      {plain ? (
        offered.map((action) => <Button key={action} icon={KINDS[action].icon} onClick={() => void run(action)}>{t(KINDS[action].label)}</Button>)
      ) : (
        <Menu
          trigger={<MenuButton>{t('plugin.file.actions')}</MenuButton>}
          entries={offered.map((action) => ({ id: action, label: t(KINDS[action].label), icon: KINDS[action].icon, onSelect: () => void run(action) }))}
        />
      )}
      {opened}
    </>
  )
}

export function useGivenFile(plugin: string, node: number | null, actions: readonly Action[], isNeeded = actions.length > 0): { entry: FileEntry | null; offered: Action[]; run: (action: Action) => Promise<void>; opened: ReactNode } {
  const t = useT()
  const [opened, setOpened] = useState<Opened | null>(null)
  const [changes, setChanges] = useState(0)
  const look = () => (node === null ? Promise.resolve(null) : httpApi.givenFile(plugin, node).catch(() => null))
  const entry = useAsyncResult<FileEntry | null>(node === null || !isNeeded ? null : `${plugin}:${node}:${changes}`, look, null, 0)
  const offered = entry ? [...new Set(actions)].filter((action) => KINDS[action].allowed(entry)) : []
  const again = () => setChanges((count) => count + 1)

  const run = async (action: Action) => {
    const fresh = await look()
    if (!fresh || !KINDS[action].allowed(fresh)) {
      notifyError(t('plugin.file.gone'))
      return again()
    }
    if (action === 'download') triggerDownload(urls.content(fresh.id, true), fresh.name)
    else setOpened({ action, entry: fresh })
  }
  const close = () => {
    setOpened(closes(opened))
    again()
  }
  return { entry, offered, run, opened: opened ? <Opened plugin={plugin} opened={opened} close={close} /> : null }
}

function Opened({ plugin, opened: { action, entry }, close }: { plugin: string; opened: Opened; close: () => void }) {
  const t = useT()
  if (action === 'share') return <ShareDialog entry={entry} onClose={close} />
  if (action === 'trash') return <TrashQuestion entry={entry} onClose={close} />
  const rename = (name: string) => httpApi.renameGivenFile(plugin, entry.id, name).then(close, (failure: unknown) => failureText(t, failure))
  const restore = (version: number, done: () => void) =>
    void httpApi.restoreGivenVersion(plugin, entry.id, version).then(done, notifyFailure)
  return (
    <Dialog onClose={close} title={entry.name}>
      {action === 'versions' ? (
        <VersionList entry={entry} restore={restore} />
      ) : (
        <NameField label={t('files.rename.label')} initial={entry.name} onSave={rename} onCancel={close} />
      )}
    </Dialog>
  )
}

function useTrashQuestion({ name, owner, place }: FileEntry): string {
  const t = useT()
  const { me } = usePage<{ me?: { id: number } | null }>().props
  if (!place) return t('plugin.file.trash', { name })
  const folder = place.kind === 'root' ? t('nav.myFiles') : place.kind === 'shared' ? t('nav.shared') : place.name
  const isOfAnother = place.kind !== 'team' && me != null && owner.id !== me.id
  if (!isOfAnother) return t('plugin.file.trashFrom', { name, folder })
  return t('plugin.file.trashShared', { name, folder, person: owner.displayName })
}

function TrashQuestion({ entry, onClose }: { entry: FileEntry; onClose: () => void }) {
  const t = useT()
  const question = useTrashQuestion(entry)
  const trash = () => {
    onClose()
    trashEntries([entry])
  }
  return (
    <Dialog
      onClose={onClose}
      title={question}
      actions={
        <>
          <Button variant="text" onClick={onClose}>
            {t('common.cancel')}
          </Button>
          <SettledButton onClick={trash}>{t('files.action.trash')}</SettledButton>
        </>
      }
    />
  )
}
