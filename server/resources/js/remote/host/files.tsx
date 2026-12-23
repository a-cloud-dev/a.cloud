import { useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { httpApi } from '@/http/client'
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
  const [write, setWrite] = useState(false)
  if (!props.open || (dismissed !== null && session.sequence() <= dismissed)) return null
  const emit = (name: 'choose' | 'close', detail: { id: number } | null) => {
    if (events.includes(name)) session.emit(id, name, detail)
  }
  const close = () => setDismissed(session.sequence())
  const choose = (entry: PickableFile) =>
    httpApi.chooseFile(session.plugin.id, { node: entry.id, write: write && props.write === true }).then(
      () => {
        emit('choose', { id: entry.id })
        close()
      },
      (failure) => notify(failureText(t, failure)),
    )
  return (
    <FileNodePicker
      title={props.label}
      description={from}
      placeholder={t(kind === 'folder' ? 'plugin.file.searchFolders' : 'plugin.file.search')}
      emptyText={t(kind === 'folder' ? 'plugin.file.noFolders' : 'plugin.file.none')}
      search={search}
      onPick={(entry) => void choose(entry)}
      footer={
        <div className="flex flex-col gap-1 pt-2">
          <p className="text-sm text-muted-foreground">{t('plugin.file.consent', { name: session.plugin.name })}</p>
          {props.write === true ? (
            <Checkbox label={t('plugin.file.allowChanges')} checked={write} onChange={(event) => setWrite(event.target.checked)} />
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
