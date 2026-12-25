import { useState, useSyncExternalStore } from 'react'
import { router } from '@inertiajs/react'
import { useT } from '@/i18n'
import { AppMark } from '@/ui/AppMark'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Dock } from '@/ui/Dock'
import { useArrivals, useAskBeforeUnload } from '@/ui/hooks/useLeaveGuard'
import { useRepeating, useWhen } from '@/ui/hooks/useWhen'
import { WrittenHere } from '@/ui/hooks/useWritten'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { RunningPill } from '@/ui/RunningPill'
import { later } from '@/ui/timers'
import { Away } from './dock.tsx'
import { answered, asked, drop, forget, heard, heldNow, keptWindow, subscribeKept, unsavedIn, windowIds, type Held, type KeptWindow } from './kept.ts'
import { LeaveGuard } from './leaving.tsx'
import { RemoteNode } from './RemoteNode.tsx'
import { wordsOf } from './words.ts'

const CHECK_MS = 30_000
const CLOSING_MS = 500
const NONE: readonly Held[] = []

const signsOut = (url: URL): boolean => url.pathname === '/logout'

function check(done: () => void) {
  asked()
  router.reload({
    only: ['installedApps'],
    onSuccess: (page) => heard(page.props),
    onHttpException: () => false,
    onNetworkError: () => false,
    onFinish: () => {
      answered()
      done()
    },
  })
}

function Pill({ held, kept }: { held: Held; kept: KeptWindow }) {
  const t = useT()
  const [isAsking, ask] = useState(false)
  const { session } = held
  const end = () => {
    ask(false)
    if (kept.closes !== undefined) session.emit(kept.closes, 'close', null)
    later(() => drop(session), CLOSING_MS)
  }
  return (
    <>
      <RunningPill
        mark={<AppMark src={session.plugin.logo} glyph={PLUGIN_ICON_GLYPHS[session.plugin.icon]} />}
        title={kept.title}
        note={t('plugin.from', { name: session.plugin.name })}
        texts={{ open: t('plugin.dock.back', { title: kept.title }), end: t('plugin.dock.end', { title: kept.title }) }}
        onOpen={() => router.visit(session.link(kept.to) ?? `/apps/${session.plugin.id}`)}
        onEnd={() => (kept.unsaved ? ask(true) : end())}
      />
      {isAsking ? <ConfirmDialog title={t('plugin.dock.leave.title')} description={t('plugin.dock.leave.body', { name: session.plugin.name })} confirmLabel={t('plugin.dock.leave.confirm')} cancelLabel={t('common.cancel')} onConfirm={end} onCancel={() => ask(false)} /> : null}
    </>
  )
}

function HeldWindows({ held }: { held: Held }) {
  const { session, isHere } = held
  const tree = useSyncExternalStore(session.subscribe, () => session.state().tree)
  const kept = keptWindow(tree)
  const isOver = !isHere && !kept && !unsavedIn(tree)
  useWhen(isOver, () => drop(session))
  useAskBeforeUnload(kept !== undefined)
  if (!isHere && !kept) return null
  return (
    <Away value={!isHere}>
      <WrittenHere value={wordsOf(session, 'window')}>
        {windowIds(tree).map((id) => (
          <RemoteNode key={id} session={session} id={id} />
        ))}
      </WrittenHere>
      {!isHere && kept ? <Pill held={held} kept={kept} /> : null}
    </Away>
  )
}

export function WindowHost() {
  const held = useSyncExternalStore(subscribeKept, heldNow, () => NONE)
  const away = held.filter((entry) => !entry.isHere)
  useArrivals(heard)
  useRepeating(away.length > 0, CHECK_MS, check)
  return (
    <>
      {away.some(({ session }) => unsavedIn(session.state().tree)) ? <LeaveGuard asks={signsOut} onDiscard={() => forget()} /> : null}
      {held.length > 0 ? (
        <Dock>
          {held.map((entry) => (
            <HeldWindows key={entry.session.plugin.id} held={entry} />
          ))}
        </Dock>
      ) : null}
    </>
  )
}
