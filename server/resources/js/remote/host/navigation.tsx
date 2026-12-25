import { RemoteNode } from './RemoteNode.tsx'
import { useTree } from './part.ts'
import type { PluginRef, Session } from './session.ts'
import { navSections } from './standing.ts'
import { useSession } from './useSession.ts'

export function Navigation({ session }: { session: Session }) {
  const tree = useTree(session)
  return navSections(tree).map((id, index) => <RemoteNode key={index} session={session} id={id} />)
}

export function PluginNavigation({ plugin }: { plugin: PluginRef }) {
  return <Navigation session={useSession(plugin)} />
}
