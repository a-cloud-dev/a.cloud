import type { PropsOf } from '@a-cloud/ui/contract'
import { liveRooms } from '@/http/liveRooms'
import { useCreated } from '@/ui/hooks/useCreated'
import { CollabText, type CollabTextProps } from '@/ui/RichText/collab/CollabText'
import type { CollabJoin } from '@/ui/RichText/collab/room'
import type { Session } from './session.ts'

export type SharedTextProps = Omit<CollabTextProps, 'join' | 'newName' | 'onSave' | 'value'> & {
  session: Session
  id: number
  node: PropsOf<'RichText'>
  events: readonly string[]
}

export default function SharedText({ session, id, node, events, ...props }: SharedTextProps) {
  const room = node.session
  const join = useCreated<CollabJoin>(() => (listener) => {
    const digest = `${session.plugin.digest}.${session.plugin.assets ?? ''}`
    return liveRooms.join({ plugin: session.plugin.id, digest, kind: room?.kind ?? '', id: room?.id ?? '' }, listener)
  })
  const save = events.includes('save') ? 'save' : 'change'
  return <CollabText {...props} value={node.value} join={join} newName={() => crypto.randomUUID()} onSave={(value) => void session.emit(id, save, value)} />
}
