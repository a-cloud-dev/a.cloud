import { useEffect, useEffectEvent, useSyncExternalStore } from 'react'
import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { WrittenHere } from '@/ui/hooks/useWritten'
import { PickedFiles, StandingStill } from './lazyParts.tsx'
import { RemoteNode } from './RemoteNode.tsx'
import type { PluginRef, Session, Shown } from './session.ts'
import { useSession } from './useSession.ts'
import { wordsOf } from './words.ts'

export function RemoteView({ plugin, shown }: { plugin: PluginRef; shown: Shown }) {
  const session = useSession(plugin)
  const { tree, failure } = useSyncExternalStore(session.subscribe, session.state)
  const phone = useIsPhone()
  const mount = useEffectEvent(() => session.mount(shown))
  const update = useEffectEvent(() => session.update(shown))
  useEffect(() => session.narrowed(phone), [session, phone])
  useEffect(() => mount(), [session])
  useEffect(() => update(), [shown.data, shown.errors, shown.files])
  return (
    <>
      {plugin.development ? <StandingStill session={session} /> : null}
      {failure !== null ? (
        <Stopped name={plugin.name} reason={failure} retry={session.retry} />
      ) : (
        <WrittenHere value={wordsOf(session, 'page')}>
          {tree.roots.filter((id) => tree.nodes.get(id)?.type !== 'Windows').map((id) => (
            <RemoteNode key={id} session={session} id={id} />
          ))}
          <Picked session={session} />
        </WrittenHere>
      )}
    </>
  )
}

function Picked({ session }: { session: Session }) {
  const picks = useSyncExternalStore(session.picks.subscribe, session.picks.get)
  return picks.length > 0 ? <PickedFiles session={session} picks={picks} /> : null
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
