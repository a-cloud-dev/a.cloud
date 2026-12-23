import { useWhileMounted } from '@/ui/hooks/useWhileMounted'
import type { Session } from '../session.ts'
import { openCall } from './store'

type Props = { session: Session; id: number; props: { room: string; title: string; to?: string }; listens: (name: string) => boolean }

export function RemoteCall({ session, id, props: { room, title, to }, listens }: Props) {
  const plugin = session.plugin.id
  useWhileMounted(
    () =>
      openCall({ plugin, room, title, to: to ?? null }, (event) => {
        if (listens(event.name)) void session.emit(id, event.name, event.name === 'people' ? event.names : null)
      }),
    `${plugin}\n${room}`,
  )
  return null
}
