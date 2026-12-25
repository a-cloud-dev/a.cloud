import { Suspense, lazy } from 'react'
import { router, usePage, usePoll } from '@inertiajs/react'
import { visibleApps } from '@/apps/registry'
import { OpenWithHost } from '@/features/opening/light'
import { useT } from '@/i18n'
import { useAccountTheme } from '@/ui/hooks/theme'
import { notificationState } from '@/ui/hooks/browserNotifications'
import { accessStateFor } from '@/ui/useAccess'
import { useAfterHistoryStep } from '@/ui/hooks/useAfterHistoryStep'
import { useHotkeyDispatcher, useRegisterHotkeys, type Hotkey } from '@/ui/hooks/hotkeys'
import { setAssistantOpen, useAssistantOpen } from './assistantState'
import { openSearch } from './openSearch'
import { openOverlay, useOverlay } from './overlayState'
import { useNews } from './useNews'
import { Arrivals } from './Arrivals'
import { useRecordRecent } from '@/ui/hooks/recentItems'
import { useWhileMounted } from '@/ui/hooks/useWhileMounted'
import { readyView } from '@/ui/readyView'
import { whenIdle } from '@/ui/timers'

const palette = readyView(() => import('./Palette').then((m) => m.Palette))
const HotkeyHelp = lazy(() => import('@/ui/HotkeyHelp').then((m) => ({ default: m.HotkeyHelp })))

const POLL_MS = 60_000
const READY_MS = 3000
const GO_KEYS: Record<string, string> = { home: 'g h', files: 'g f' }

function Polling() {
  usePoll(POLL_MS, { only: ['notifications'] }, { keepAlive: notificationState() === 'granted' })
  return null
}

export function Overlays() {
  const t = useT()
  const { props } = usePage()
  const overlay = useOverlay()
  const assistantOpen = useAssistantOpen()
  const isAdmin = props.me?.isAdmin === true
  useRecordRecent()
  useWhileMounted(() => whenIdle(() => void palette.prepare().catch(() => undefined), READY_MS))
  const isLive = useNews(String(props.me?.id ?? ''), (app) =>
    router.reload(app === null ? { only: ['notifications'] } : { only: ['badges', 'notifications'], headers: { 'x-acloud-badge': app } }),
  )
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
      return keys ? [{ id: `go.${app.id}`, keys, label: t('shell.hotkeys.go', { app: t(app.label) }), group: navigation, run: () => router.visit(app.home) }] : []
    })
    return [
      { id: 'palette', keys: 'mod+k', label: t('shell.hotkeys.palette'), group: general, global: true, run: openSearch },
      ...(props.aiEnabled === true ? [{ id: 'ai', keys: 'g a', label: t('shell.hotkeys.ai'), group: general, run: () => setAssistantOpen(!assistantOpen) }] : []),
      { id: 'help', keys: '?', label: t('shell.hotkeys.help'), group: general, run: () => openOverlay('help') },
      ...jumps,
    ]
  })()
  useRegisterHotkeys(hotkeys)
  return (
    <Suspense fallback={null}>
      {isLive ? null : <Polling />}
      <OpenWithHost />
      <Arrivals />
      {overlay === 'palette' ? <palette.View /> : null}
      {overlay === 'help' ? <HotkeyHelp open onOpenChange={(next) => openOverlay(next ? 'help' : null)} title={t('shell.hotkeys.title')} closeLabel={t('common.close')} /> : null}
    </Suspense>
  )
}
