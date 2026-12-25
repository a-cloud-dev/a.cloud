import { useEffect, useEffectEvent } from 'react'
import { usePage } from '@inertiajs/react'
import { drop, hold, leave, unsavedIn } from './kept.ts'
import { LeaveGuard } from './leaving.tsx'
import { useTree } from './part.ts'
import type { PluginRef } from './session.ts'
import { useSession } from './useSession.ts'

const outside = (plugin: PluginRef) => (url: URL) => url.pathname !== `/apps/${plugin.id}` && !url.pathname.startsWith(`/apps/${plugin.id}/`)

export function PluginWindows({ plugin }: { plugin: PluginRef }) {
  const session = useSession(plugin)
  const tree = useTree(session)
  const { me } = usePage<{ me?: { id?: number } }>().props
  const shown = useEffectEvent(() => hold(session, me?.id))
  const left = useEffectEvent(() => leave(session))
  useEffect(() => {
    shown()
    return () => left()
  }, [session])
  return unsavedIn(tree) ? <LeaveGuard asks={outside(plugin)} name={plugin.name} onDiscard={() => drop(session)} /> : null
}
