import { useSyncExternalStore } from 'react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { useMirror } from '@/ui/hooks/useMirror'
import { RemoteNode } from './RemoteNode.tsx'
import { sessionFor, type PluginRef, type Shown } from './session.ts'

export function RemoteView({ plugin, shown }: { plugin: PluginRef; shown: Shown }) {
  const t = useT()
  const session = sessionFor(plugin)
  const { tree, failure } = useSyncExternalStore(session.subscribe, session.state)
  useMirror(
    session,
    shown.data,
    shown.errors,
    () => session.mount(shown),
    () => session.update(shown),
  )
  if (failure !== null) {
    return (
      <Empty
        role="alert"
        title={t('plugin.failed.title')}
        body={t('plugin.failed.body', { name: plugin.name })}
        action={<Button variant="filled" onClick={session.retry}>{t('plugin.reload')}</Button>}
      />
    )
  }
  return tree.roots.map((id) => <RemoteNode key={id} session={session} id={id} />)
}
