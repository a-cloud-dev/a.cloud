import { useSyncExternalStore } from 'react'
import type { Tree, TreeNode } from '@a-cloud/ui/check'
import { Dock } from '@/ui/Dock'
import { useCloseOnLeave } from '@/ui/hooks/useLeaveGuard'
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

export function PluginWindows({ plugin }: { plugin: PluginRef }) {
  const session = sessionFor(plugin)
  const tree = useSyncExternalStore(session.subscribe, () => session.state().tree)
  useCloseOnLeave(session, () => session.close())
  const unsaved = windowIds(tree).some((id) => {
    const node = tree.nodes.get(id)
    return node?.type === 'DockWindow' && node.props.unsaved === true
  })
  return (
    <>
      {unsaved ? <LeaveGuard plugin={plugin} /> : null}
      <DockedWindows session={session} />
    </>
  )
}
