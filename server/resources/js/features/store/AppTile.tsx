import { Link } from '@inertiajs/react'
import type { StoreCardView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Picture } from '@/ui/Picture'
import { Tile } from '@/ui/Tile'
import { AppMark } from './AppMark'
import { appHref, CardAction } from './CardAction'

export function AppTile({ card }: { card: StoreCardView }) {
  const t = useT()
  const isWaiting = card.needs.length > 0
  const action =
    isWaiting && card.state === 'installed' ? (
      <Button variant="outlined" href={`/admin/apps/${encodeURIComponent(card.id)}?tab=settings`} aria-label={`${t('store.settings.enter')}: ${card.name}`}>
        {t('store.settings.enter')}
      </Button>
    ) : (
      <CardAction card={card} />
    )
  return (
    <Tile
      flush
      wrapped
      warning={isWaiting || card.needsUpdate}
      leading={<AppMark card={card} />}
      title={
        <Link href={appHref(card.id)} className="rounded-sm no-underline outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/40">
          {card.name}
        </Link>
      }
      description={card.needsUpdate ? t('store.needsUpdate') : isWaiting ? t('store.settings.needs', { name: card.name, settings: card.needs.join(', ') }) : card.summary}
      trailing={action}
    >
      {card.screenshot ? (
        <Link href={appHref(card.id)} tabIndex={-1} aria-hidden="true" className="block border-b border-border">
          <Picture src={card.screenshot.url} shape="banner" />
        </Link>
      ) : null}
    </Tile>
  )
}
