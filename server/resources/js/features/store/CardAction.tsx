import type { StoreCardView } from '@/types/api'
import { useT, type Translator } from '@/i18n'
import { Button } from '@/ui/Button'

export function appHref(id: string): string {
  return `/store/apps/${encodeURIComponent(id)}`
}

export function problemOf(card: StoreCardView, t: Translator): string | null {
  if (card.cannotStart) return t('store.cannotStart')
  if (card.needsCloud !== null && (card.state === 'available' || card.needsUpdate)) return t('store.needsCloud', { version: card.needsCloud })
  return card.needsUpdate ? t('store.needsUpdate') : null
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
  if (card.mustChooseSource) {
    return primary ? null : (
      <Button variant="outlined" href={appHref(card.id)} aria-label={`${t('store.chooseSource')}: ${card.name}`}>
        {t('store.chooseSource')}
      </Button>
    )
  }
  if (card.needsCloud !== null) return null
  const label = t(card.state === 'installed' ? 'store.tryAgain' : card.state === 'update' ? 'store.update' : 'store.install')
  return (
    <Button variant={primary ? 'filled' : 'outlined'} href={`${appHref(card.id)}?install=true`} aria-label={`${label}: ${card.name}`}>
      {label}
    </Button>
  )
}
