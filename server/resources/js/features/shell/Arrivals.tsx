import { router, usePage } from '@inertiajs/react'
import { appLabel } from '@/apps/registry'
import { useInstalledApps } from '@/apps/installed'
import { useLocale, useT } from '@/i18n'
import type { NotificationItem } from '@/types/api'
import { useArrivals } from '@/ui/arrivals'
import { useOwnersInFront } from '@/ui/cardsInFront'
import { Notice } from '@/ui/Notice'
import { markRead } from './markRead'
import { textOf } from './noticeText'
import { openOverlay } from './overlayState'

const HIDDEN_WAIT_MS = 1500
const LISTED = 3

const leadsHere = (href: string, url: string) => href.split('#')[0] === url.split('#')[0]

export function Arrivals({ hiddenWaitMs = HIDDEN_WAIT_MS }: { hiddenWaitMs?: number }) {
  const t = useT()
  const locale = useLocale()
  const installed = useInstalledApps()
  const { props, url } = usePage()
  const { me, notifications } = props
  const inFront = useOwnersInFront()
  const say = (items: NotificationItem[]) => {
    const [first] = items
    const listed = items.slice(0, LISTED).map((item) => textOf(item, t, locale))
    const title = items.length === 1 && first ? appLabel(first.app, t, installed) : t('shell.notifications.several', { count: items.length })
    return { title, body: listed.join('\n') }
  }
  const isHere = (item: NotificationItem) => {
    if (item.href === null || !leadsHere(item.href, url)) return false
    markRead({ id: item.id })()
    return true
  }
  const { cards, dismiss } = useArrivals({ owner: String(me?.id ?? ''), items: notifications?.items, hiddenWaitMs, quiet: (item) => inFront.includes(item.app), isHere, say })
  const [first] = cards
  if (!first) return null
  const { title, body } = say(cards)
  const open = () => {
    dismiss()
    if (cards.length > 1) return openOverlay('notifications')
    router.visit(first.href ?? '/home', { onFinish: markRead({ id: first.id }) })
  }
  return <Notice polite label={t('shell.notifications.new')} title={title} text={body} actions={[{ id: 'open', label: t('shell.notifications.open'), tone: 'primary' }]} onAction={open} onClose={dismiss} />
}
