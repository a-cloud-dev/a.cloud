import { router } from '@inertiajs/react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { isRefused, liveRooms } from '@/http/liveRooms'
import { useCreated } from '@/ui/hooks/useCreated'
import { CollabText, type CollabTextProps } from '@/ui/RichText/collab/CollabText'
import type { CollabJoin } from '@/ui/RichText/collab/room'
import { renewOnce } from './renewal.ts'
import type { Session } from './session.ts'

export type SharedTextProps = Omit<CollabTextProps, 'place' | 'join' | 'attach' | 'newName' | 'onSave' | 'value'> & {
  session: Session
  id: number
  node: PropsOf<'RichText'>
  events: readonly string[]
}

export default function SharedText({ session, id, node, events, ...props }: SharedTextProps) {
  const room = node.session
  const join = useCreated<CollabJoin>(() => (listener) => {
    const digest = `${session.plugin.digest}.${session.plugin.assets ?? ''}`
    const hear: typeof listener = (message) => {
      listener(message)
      if (message.t === 'closed' && message.reason === 'updated') renewOnce(`${session.plugin.id} ${digest}`, () => router.reload({ preserveErrors: true }))
    }
    const joined = liveRooms.join({ plugin: session.plugin.id, digest, kind: room?.kind ?? '', id: room?.id ?? '' }, hear)
    const snapshot = (version: number, data: string) =>
      joined.snapshot(version, data).then(
        () => true,
        (failure: unknown) => {
          if (isRefused(failure)) return false
          throw failure
        },
      )
    return { ...joined, snapshot }
  })
  const place = `${session.plugin.id}/${room?.kind ?? ''}/${room?.id ?? ''}`
  const save = events.includes('save') ? 'save' : 'change'
  return <CollabText {...props} value={node.value} place={place} join={join} attach={(flush) => session.editor(id, flush)} newName={() => crypto.randomUUID()} onSave={(value) => void session.emit(id, save, value)} />
}
