import { useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { httpApi } from '@/http/client'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { FileNodePicker, type PickableFile } from '@/ui/FileNodePicker'
import { Checkbox } from '@/ui/Fields'
import { notify } from '@/ui/hooks/snackbar'
import type { Session } from './session.ts'

type Props = { session: Session; id: number; from: string; props: PropsOf<'FilePicker'>; events: readonly string[] }

export function RemoteFilePicker({ session, id, from, props, events }: Props) {
  const t = useT()
  const kind = props.kind ?? 'file'
  const accept = (props.accept ?? []).join(',')
  const search = async (query: string) => (await httpApi.pickable(query, kind, accept)).entries
  const [dismissed, setDismissed] = useState<number | null>(null)
  const [asked, setAsked] = useState<{ write: boolean; needing: PickableFile | null }>({ write: false, needing: null })
  const { write, needing } = asked
  const setNeeding = (next: PickableFile | null) => setAsked({ write, needing: next })
  if (!props.open || (dismissed !== null && session.sequence() <= dismissed)) return null
  const emit = (name: 'choose' | 'close', detail: { id: number; write?: boolean } | null) => {
    if (events.includes(name)) session.emit(id, name, detail)
  }
  const close = () => {
    setNeeding(null)
    setDismissed(session.sequence())
  }
  const choose = (entry: PickableFile, allowed: boolean) =>
    httpApi.chooseFile(session.plugin.id, { node: entry.id, write: allowed }).then(
      () => {
        emit('choose', props.write === 'needed' ? { id: entry.id, write: allowed } : { id: entry.id })
        close()
      },
      (failure) => notify(failureText(t, failure)),
    )
  if (needing) {
    return (
      <Dialog
        open
        onOpenChange={(next) => (next ? undefined : setNeeding(null))}
        title={needing.name}
        description={t('plugin.file.consent', { name: session.plugin.name })}
        actions={
          <>
            <Button variant="text" onClick={() => void choose(needing, false)}>{t('plugin.file.readOnly')}</Button>
            <Button variant="filled" onClick={() => void choose(needing, true)}>{t('plugin.file.openToChange')}</Button>
          </>
        }
      />
    )
  }
  return (
    <FileNodePicker
      title={props.label}
      description={from}
      placeholder={t(kind === 'folder' ? 'plugin.file.searchFolders' : 'plugin.file.search')}
      emptyText={t(kind === 'folder' ? 'plugin.file.noFolders' : 'plugin.file.none')}
      nothingYet={t(kind === 'folder' ? 'plugin.file.noFoldersYet' : 'plugin.file.noneYet')}
      search={search}
      onPick={(entry) => (props.write === 'needed' ? setNeeding(entry) : void choose(entry, write && props.write === true))}
      footer={
        <div className="flex flex-col gap-1 pt-2">
          <p className="text-sm text-muted-foreground">{t('plugin.file.consent', { name: session.plugin.name })}</p>
          {props.write === true ? (
            <Checkbox label={t('plugin.file.allowChanges')} checked={write} onChange={(event) => setAsked({ write: event.target.checked, needing })} />
          ) : null}
        </div>
      }
      onClose={() => {
        emit('close', null)
        close()
      }}
    />
  )
}

export function filesAddress(node: number, name: string): string {
  return `/files/search?${new URLSearchParams({ q: name, open: String(node) }).toString()}`
}
