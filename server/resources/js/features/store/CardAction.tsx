import type { StoreCardView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'

export function appHref(id: string): string {
  return `/store/apps/${encodeURIComponent(id)}`
}

export function problemOf(card: StoreCardView) {
  if (card.cannotStart) return 'store.cannotStart'
  return card.needsUpdate ? 'store.needsUpdate' : null
}

export function CardAction({ card, primary = false }: { card: StoreCardView; primary?: boolean }) {
  const t = useT()
  if (card.state === 'installed' && !card.cannotStart) {
    return card.openUrl && !card.needsUpdate ? (
      <Button variant="outlined" href={card.openUrl} aria-label={`${t('store.open')}: ${card.name}`}>
        {t('store.open')}
      </Button>
    ) : null
  }
  const label = t(card.state === 'installed' ? 'store.tryAgain' : card.state === 'update' ? 'store.update' : 'store.install')
  return (
    <Button variant={primary ? 'filled' : 'outlined'} href={`${appHref(card.id)}?install=true`} aria-label={`${label}: ${card.name}`}>
      {label}
    </Button>
  )
}
