import { useEffect, useEffectEvent, useSyncExternalStore, type ReactNode } from 'react'
import { usePage } from '@inertiajs/react'
import { BegunLine } from '@/features/beginning/light'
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
          <Begun session={session}>
            {tree.roots.filter((id) => tree.nodes.get(id)?.type !== 'Windows').map((id) => (
              <RemoteNode key={id} session={session} id={id} />
            ))}
          </Begun>
          <Picked session={session} />
        </WrittenHere>
      )}
    </>
  )
}

function Begun({ session, children }: { session: Session; children: ReactNode }) {
  const isBegun = useSyncExternalStore(session.subscribe, session.begun.now) !== null
  const shown = useSyncExternalStore(session.subscribe, session.begun.shown)
  if (!isBegun) return children
  return (
    <div className="flex h-full min-h-0 flex-col">
      {shown ? <BegunLine app={session.plugin.name} from={shown.from} isTab={shown.isTab} /> : null}
      <div className="min-h-0 flex-1">{children}</div>
    </div>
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
