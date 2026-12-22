import { useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { httpApi } from '@/http/client'
import { FileNodePicker } from '@/ui/FileNodePicker'
import type { Session } from './session.ts'

async function searchFiles(query: string) {
  return (await httpApi.suggest(query)).entries.filter((entry) => !entry.isDir)
}

type Props = { session: Session; id: number; from: string; props: PropsOf<'FilePicker'>; events: readonly string[] }

export function RemoteFilePicker({ session, id, from, props, events }: Props) {
  const t = useT()
  const [dismissed, setDismissed] = useState<number | null>(null)
  if (!props.open || (dismissed !== null && session.sequence() <= dismissed)) return null
  const emit = (name: 'choose' | 'close', detail: { id: number } | null) => {
    if (events.includes(name)) session.emit(id, name, detail)
  }
  const close = () => setDismissed(session.sequence())
  return (
    <FileNodePicker
      title={props.label}
      description={from}
      placeholder={t('plugin.file.search')}
      emptyText={t('plugin.file.none')}
      search={searchFiles}
      onPick={(entry) => {
        emit('choose', { id: entry.id })
        close()
      }}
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
