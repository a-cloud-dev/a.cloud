import { useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { uploadForPlugin } from '@/http/pluginCall'
import { Banner } from '@/ui/Banner'
import { notifyError } from '@/ui/hooks/snackbar'
import type { Session } from './session.ts'

type Props = { session: Session; id: number; props: PropsOf<'Banner'>; events: readonly string[]; src?: string }

export function RemoteBanner({ session, id, props, events, src }: Props) {
  const t = useT()
  const [busy, setBusy] = useState<number | undefined>(undefined)
  const listens = (name: string) => events.includes(name)
  const choose = (file: File) => {
    setBusy(0)
    session.uploads.track(uploadForPlugin(session.plugin.id, file, setBusy)).then(
      (upload) => {
        setBusy(undefined)
        session.emit(id, 'choose', { id: upload, name: file.name, size: file.size })
      },
      (cause: unknown) => {
        console.warn(`upload failed: ${String(cause)}`)
        setBusy(undefined)
        notifyError(t('upload.failed'))
      },
    )
  }
  return (
    <Banner
      colour={props.colour}
      src={src}
      alt={props.alt}
      position={props.position}
      busy={busy}
      texts={{
        choose: t(src === undefined ? 'plugin.cover.add' : 'plugin.cover.change'),
        move: t('plugin.cover.move'),
        remove: t('plugin.cover.remove'),
        save: t('plugin.cover.save'),
        cancel: t('common.cancel'),
        handle: t('plugin.cover.handle'),
      }}
      onChoose={listens('choose') ? choose : undefined}
      onMove={listens('move') ? (position) => void session.emit(id, 'move', position) : undefined}
      onRemove={listens('remove') ? () => void session.emit(id, 'remove', null) : undefined}
    />
  )
}
