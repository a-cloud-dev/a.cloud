import { useSyncExternalStore } from 'react'
import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { useMirror } from '@/ui/hooks/useMirror'
import { RemoteNode } from './RemoteNode.tsx'
import { sessionFor, type PluginRef, type Shown } from './session.ts'

export function RemoteView({ plugin, shown }: { plugin: PluginRef; shown: Shown }) {
  const session = sessionFor(plugin)
  const { tree, failure } = useSyncExternalStore(session.subscribe, session.state)
  useMirror(
    session,
    shown.data,
    shown.errors,
    () => session.mount(shown),
    () => session.update(shown),
    shown.files,
  )
  if (failure !== null) return <Stopped name={plugin.name} reason={failure} retry={session.retry} />
  return tree.roots.filter((id) => tree.nodes.get(id)?.type !== 'Windows').map((id) => <RemoteNode key={id} session={session} id={id} />)
}

function Stopped({ name, reason, retry }: { name: string; reason: string; retry: () => void }) {
  const t = useT()
  const isAdmin = usePage<{ me?: { isAdmin?: boolean } }>().props.me?.isAdmin === true
  const body = t('plugin.failed.body', { name })
  return (
    <Empty
      role="alert"
      title={t('plugin.failed.title')}
      body={isAdmin ? `${body} ${t('plugin.failed.reason', { reason })}` : body}
      action={<Button variant="filled" onClick={retry}>{t('plugin.reload')}</Button>}
    />
  )
}
