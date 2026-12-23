import { useSyncExternalStore } from 'react'
import { usePage } from '@inertiajs/react'
import { useWhileShown } from '@/ui/hooks/useLeaveGuard'
import { drop, hold, leave, unsavedIn } from './kept.ts'
import { LeaveGuard } from './leaving.tsx'
import { sessionFor, type PluginRef } from './session.ts'

const outside = (plugin: PluginRef) => (url: URL) => url.pathname !== `/apps/${plugin.id}` && !url.pathname.startsWith(`/apps/${plugin.id}/`)

export function PluginWindows({ plugin }: { plugin: PluginRef }) {
  const session = sessionFor(plugin)
  const tree = useSyncExternalStore(session.subscribe, () => session.state().tree)
  const { me } = usePage<{ me?: { id?: number } }>().props
  useWhileShown(
    session,
    () => hold(session, me?.id),
    () => leave(session),
  )
  return unsavedIn(tree) ? <LeaveGuard asks={outside(plugin)} name={plugin.name} onDiscard={() => drop(session)} /> : null
}
