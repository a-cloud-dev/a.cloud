import { useEffect, useEffectEvent, useRef } from 'react'
import { uploadForPlugin } from '@/http/pluginCall'
import { useT } from '@/i18n'
import { accepts } from '@/ui/accepts'
import { UploadCorner } from '@/ui/UploadCorner'
import { UploadRows } from '@/ui/UploadRows'
import { isPending, uploadedOf, useFieldUploads, type Apply, type UploadItem } from '@/ui/useFieldUploads'
import type { Pick } from './picks.ts'
import type { Session } from './session.ts'

function PickedRows({ session, pick }: { session: Session; pick: Pick }) {
  const t = useT()
  const begun = useRef(false)
  const upload = (file: File, onProgress: (percent: number) => void) => session.uploads.track(uploadForPlugin(session.plugin.id, file, onProgress))
  const finish = (now: readonly UploadItem[], apply: Apply) => {
    if (now.some(isPending)) return
    const files = uploadedOf(now)
    if (files.length > 0 && session.node(pick.node)) session.emit(pick.node, 'file', { id: pick.id, files })
    if (apply((before) => before.filter((item) => item.id === undefined)).length === 0) session.picks.drop(pick.key)
  }
  const { items, add, apply, remove } = useFieldUploads(upload, t('upload.failed'), finish)
  const begin = useEffectEvent(() => {
    if (begun.current) return
    begun.current = true
    pick.files.forEach((file) => add(file, { refused: accepts(pick.accept, file) ? undefined : t('plugin.upload.refused') }))
  })
  useEffect(() => begin(), [])
  return <UploadRows items={items} remove={(key) => finish(remove(key), apply)} />
}

export default function PickedFiles({ session, picks }: { session: Session; picks: readonly Pick[] }) {
  return (
    <UploadCorner label={picks[0]?.label ?? ''}>
      {picks.map((pick) => (
        <PickedRows key={pick.key} session={session} pick={pick} />
      ))}
    </UploadCorner>
  )
}
