import { useEffect, useState } from 'react'
import { router } from '@inertiajs/react'
import { useT } from '@/i18n'
import { AppMark } from '@/ui/AppMark'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Dock } from '@/ui/Dock'
import { beforeUnload } from '@/ui/dom/beforeUnload'
import { WrittenHere } from '@/ui/hooks/useWritten'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { RunningPill } from '@/ui/RunningPill'
import { later } from '@/ui/timers'
import { Away } from './dock.tsx'
import { answered, asked, drop, forget, heard, keptWindow, unsavedIn, useHeld, windowIds, type Held, type KeptWindow } from './kept.ts'
import { LeaveGuard } from './leaving.tsx'
import { useTree } from './part.ts'
import { RemoteNode } from './RemoteNode.tsx'
import { wordsOf } from './words.ts'

const CHECK_MS = 30_000
const CLOSING_MS = 500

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

function keepChecking(): () => void {
  let isOver = false
  let cancel = () => {}
  const wait = () => {
    if (!isOver) cancel = later(() => check(wait), CHECK_MS)
  }
  wait()
  return () => {
    isOver = true
    cancel()
  }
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
  const tree = useTree(session)
  const kept = keptWindow(tree)
  const isOver = !isHere && !kept && !unsavedIn(tree)
  const isKept = kept !== undefined
  useEffect(() => {
    if (isOver) drop(session)
  }, [isOver, session])
  useEffect(() => (isKept ? beforeUnload(() => true) : undefined), [isKept])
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
  const held = useHeld()
  const away = held.filter((entry) => !entry.isHere)
  const isAway = away.length > 0
  useEffect(() => router.on('navigate', (event) => heard(event.detail.page.props)), [])
  useEffect(() => (isAway ? keepChecking() : undefined), [isAway])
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
