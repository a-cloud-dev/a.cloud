import { Suspense, lazy } from 'react'
import { router, usePage, usePoll } from '@inertiajs/react'
import { visibleApps } from '@/apps/registry'
import { BeginHost } from '@/features/beginning/shellParts'
import { OpenWithHost } from '@/features/opening/light'
import { useT } from '@/i18n'
import { useAccountTheme } from '@/ui/theme'
import { notificationState } from '@/ui/dom/browserNotifications'
import { accessStateFor } from '@/ui/accessState'
import { useAfterHistoryStep } from '@/ui/useAfterHistoryStep'
import { useHotkeyDispatcher, useRegisterHotkeys, type Hotkey } from '@/ui/hotkeys'
import { setAssistantOpen, useAssistantOpen } from './assistantState'
import { openSearch } from './openSearch'
import { openOverlay, useOverlay } from './overlayState'
import { signOutAsked } from './signOut'
import { useStore } from '@/store'
import { useNews } from './useNews'
import { type OpenApp, reloadForNews } from './reloadForNews'
import { Arrivals } from './Arrivals'
import { LettersKept } from '@/ui/LettersKept'
import { useRecordRecent } from '@/ui/recentItems'
import { useWhileMounted } from '@/ui/hooks/useWhileMounted'
import { readyView } from '@/ui/readyView'
import { whenIdle } from '@/ui/timers'

const palette = readyView(() => import('./Palette').then((m) => m.Palette), <PaletteComing />)
const HotkeyHelp = lazy(() => import('@/ui/HotkeyHelp').then((m) => ({ default: m.HotkeyHelp })))

const POLL_MS = 60_000
const READY_MS = 3000
const GO_KEYS: Record<string, string> = { home: 'g h', files: 'g f' }

function PaletteComing() {
  const t = useT()
  return <LettersKept label={t('shell.palette.title')} onClose={() => openOverlay(null)} />
}

function Polling() {
  usePoll(POLL_MS, { only: ['notifications'] }, { keepAlive: notificationState() === 'granted' })
  return null
}

export function Overlays() {
  const t = useT()
  const { props } = usePage<{ plugin?: OpenApp }>()
  const overlay = useOverlay()
  const leaving = useStore(signOutAsked)
  const assistantOpen = useAssistantOpen()
  const isAdmin = props.me?.isAdmin === true
  useRecordRecent()
  useWhileMounted(() => whenIdle(() => void palette.prepare().catch(() => undefined), READY_MS))
  const isLive = useNews(String(props.me?.id ?? ''), (app) => reloadForNews(app, Object.keys(props.badges ?? {}).length > 0, props.plugin))
  useAfterHistoryStep(() => router.reload({ only: ['notifications'] }))
  useAccountTheme(props.preferences?.theme)
  useHotkeyDispatcher()
  const hotkeys: Hotkey[] = (() => {
    const general = t('shell.hotkeys.general')
    const navigation = t('shell.hotkeys.navigation')
    const jumps = visibleApps(isAdmin, props.access)
      .filter((app) => accessStateFor(props.access, app.id).allowed)
      .flatMap((app) => {
      const keys = GO_KEYS[app.id]
      return keys ? [{ id: `go.${app.id}`, keys, label: t('shell.hotkeys.go', { app: t(app.label) }), group: navigation, core: true, run: () => router.visit(app.home) }] : []
    })
    return [
      { id: 'palette', keys: 'mod+k', label: t('shell.hotkeys.palette'), group: general, global: true, core: true, run: openSearch },
      ...(props.aiEnabled === true ? [{ id: 'ai', keys: 'g a', label: t('shell.hotkeys.ai'), group: general, core: true, run: () => setAssistantOpen(!assistantOpen) }] : []),
      { id: 'help', keys: '?', label: t('shell.hotkeys.help'), group: general, core: true, run: () => openOverlay('help') },
      ...jumps,
    ]
  })()
  useRegisterHotkeys(hotkeys)
  return (
    <Suspense fallback={null}>
      {isLive ? null : <Polling />}
      <OpenWithHost />
      <BeginHost />
      <Arrivals />
      {overlay === 'palette' ? <palette.View /> : null}
      {leaving ? <leaving.Question said={leaving.said} /> : null}
      {overlay === 'help' ? <HotkeyHelp onClose={() => openOverlay(null)} /> : null}
    </Suspense>
  )
}
