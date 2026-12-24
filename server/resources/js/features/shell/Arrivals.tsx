import { router, usePage } from '@inertiajs/react'
import { appLabel } from '@/apps/registry'
import { useInstalledApps } from '@/apps/installed'
import { call } from '@/http/client'
import { useLocale, useT } from '@/i18n'
import type { NotificationItem } from '@/types/api'
import { useArrivals } from '@/ui/hooks/arrivals'
import { Notice } from '@/ui/Notice'
import { textOf } from './noticeText'
import { openOverlay } from './overlayState'

const HIDDEN_WAIT_MS = 1500
const LISTED = 3

export function Arrivals({ hiddenWaitMs = HIDDEN_WAIT_MS }: { hiddenWaitMs?: number }) {
  const t = useT()
  const locale = useLocale()
  const installed = useInstalledApps()
  const { me, notifications } = usePage().props
  const say = (items: NotificationItem[]) => {
    const [first] = items
    const listed = items.slice(0, LISTED).map((item) => textOf(item, t, locale))
    const title = items.length === 1 && first ? appLabel(first.app, t, installed) : t('shell.notifications.several', { count: items.length })
    return { title, body: listed.join('\n') }
  }
  const { cards, dismiss } = useArrivals({ owner: String(me?.id ?? ''), items: notifications?.items, hiddenWaitMs, say })
  const [first] = cards
  if (!first) return null
  const { title, body } = say(cards)
  const open = () => {
    dismiss()
    if (cards.length > 1) return openOverlay('notifications')
    void call<null>('post', '/notifications/read', { id: first.id }).catch(() => undefined)
    router.visit(first.href ?? '/home')
  }
  return <Notice polite label={t('shell.notifications.new')} title={title} text={body} actions={[{ id: 'open', label: t('shell.notifications.open'), tone: 'primary' }]} onAction={open} closeLabel={t('common.close')} onClose={dismiss} />
}
