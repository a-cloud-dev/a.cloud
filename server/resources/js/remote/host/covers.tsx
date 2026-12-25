import { useState } from 'react'
import { useT } from '@/i18n'
import { uploadForPlugin } from '@/http/pluginCall'
import { Banner } from '@/ui/Banner'
import { notifyError } from '@/ui/dom/snackbar'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'

export function RemoteBanner({ session, node }: PartProps<'Banner'>) {
  const { id, props } = node
  const on = sends(session, node)
  const src = fileAddress(usePageFiles(session), props.file)
  const t = useT()
  const [busy, setBusy] = useState<number | undefined>(undefined)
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
      onChoose={node.events.includes('choose') ? choose : undefined}
      onMove={on('move', (position: number) => position)}
      onRemove={on('remove')}
    />
  )
}
