import { useSyncExternalStore } from 'react'
import { router, usePage } from '@inertiajs/react'
import { isRefused, liveRooms } from '@/http/liveRooms'
import { useCreated } from '@/ui/hooks/useCreated'
import { CollabText, type CollabTextProps } from '@/ui/RichText/collab/CollabText'
import type { CollabJoin, CollabRoom } from '@/ui/RichText/collab/room'
import { HELD_TEXT } from './touch.ts'
import { renewOnce } from './renewal.ts'
import type { PartProps } from './part.ts'

function joinWhenFree(session: PartProps<'RichText'>['session'], join: CollabJoin): CollabJoin {
  return (listener) => {
    if (!session.begun.holdsBack()) return join(listener)
    let room: CollabRoom | null = null
    let isLeft = false
    const joined = session.begun.free().then(() => {
      if (isLeft) throw new Error('the text was left before it was shared')
      return (room = join(listener))
    })
    joined.catch(() => undefined)
    return {
      send: async (...given) => (await joined).send(...given),
      presence: async (...given) => (await joined).presence(...given),
      snapshot: async (...given) => (await joined).snapshot(...given),
      hurry: (...given) => room?.hurry(...given),
      leave: () => {
        isLeft = true
        room?.leave()
      },
    }
  }
}

export type SharedTextProps = Omit<CollabTextProps, 'place' | 'join' | 'attach' | 'newName' | 'onSave' | 'value'> & PartProps<'RichText'>

export default function SharedText({ session, node: { id, props: text, events }, ...props }: SharedTextProps) {
  const room = text.session
  const join = useCreated<CollabJoin>(() => joinWhenFree(session, (listener) => {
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
  }))
  const { me } = usePage<{ me?: { id: number } | null }>().props
  const place = `${session.plugin.id}/${room?.kind ?? ''}/${room?.id ?? ''}/${me?.id ?? ''}`
  const save = events.includes('save') ? 'save' : 'change'
  const isHeld = useSyncExternalStore(session.subscribe, session.begun.holdsBack)
  const shown = <CollabText {...props} value={text.value} place={place} join={join} attach={(flush) => session.editor(id, flush)} newName={() => crypto.randomUUID()} onSave={(value) => void session.emit(id, save, value)} />
  return <div {...{ [HELD_TEXT]: isHeld || undefined }} className="contents">{shown}</div>
}
