import { useSyncExternalStore } from 'react'
import type { Tree, TreeNode } from '@a-cloud/ui/check'
import { Dock } from '@/ui/Dock'
import { useWhileShown } from '@/ui/hooks/useLeaveGuard'
import { usePage } from '@inertiajs/react'
import { keep, release, unsavedIn } from './kept.ts'
import { RemoteNode } from './RemoteNode.tsx'
import { LeaveGuard } from './leaving.tsx'
import { sessionFor, type PluginRef, type Session } from './session.ts'

const windowsOf = (tree: Tree): TreeNode | undefined => tree.roots.map((id) => tree.nodes.get(id)).find((node) => node?.type === 'Windows')

const windowIds = (tree: Tree): number[] => (windowsOf(tree)?.children ?? []).filter((child) => typeof child === 'number')

export function DockedWindows({ session }: { session: Session }) {
  const tree = useSyncExternalStore(session.subscribe, () => session.state().tree)
  const ids = windowIds(tree)
  if (ids.length === 0) return null
  return (
    <Dock>
      {ids.map((id) => (
        <RemoteNode key={id} session={session} id={id} />
      ))}
    </Dock>
  )
}

const outside = (plugin: PluginRef) => (url: URL) => url.pathname !== `/apps/${plugin.id}` && !url.pathname.startsWith(`/apps/${plugin.id}/`)

export function PluginWindows({ plugin }: { plugin: PluginRef }) {
  const session = sessionFor(plugin)
  const tree = useSyncExternalStore(session.subscribe, () => session.state().tree)
  const { me } = usePage<{ me?: { id?: number } }>().props
  useWhileShown(
    session,
    () => release(session),
    () => (unsavedIn(session.state().tree) ? keep(session, me?.id) : session.close()),
  )
  return (
    <>
      {unsavedIn(tree) ? <LeaveGuard asks={outside(plugin)} name={plugin.name} onDiscard={() => session.close()} /> : null}
      <DockedWindows session={session} />
    </>
  )
}
