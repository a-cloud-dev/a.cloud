import { useSyncExternalStore } from 'react'
import { RemoteNode } from './RemoteNode.tsx'
import type { PluginRef, Session } from './session.ts'
import { navSections } from './standing.ts'
import { useSession } from './useSession.ts'

export function Navigation({ session }: { session: Session }) {
  const tree = useSyncExternalStore(session.subscribe, () => session.state().tree)
  return navSections(tree).map((id, index) => <RemoteNode key={index} session={session} id={id} />)
}

export function PluginNavigation({ plugin }: { plugin: PluginRef }) {
  return <Navigation session={useSession(plugin)} />
}
