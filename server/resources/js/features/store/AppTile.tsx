import { Link } from '@inertiajs/react'
import type { StoreCardView } from '@/types/api'
import { Picture } from '@/ui/Picture'
import { Tile } from '@/ui/Tile'
import { AppMark } from './AppMark'
import { appHref, CardAction } from './CardAction'

export function AppTile({ card }: { card: StoreCardView }) {
  return (
    <Tile
      flush
      wrapped
      leading={<AppMark card={card} />}
      title={
        <Link href={appHref(card.id)} className="rounded-sm no-underline outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/40">
          {card.name}
        </Link>
      }
      description={card.summary}
      trailing={<CardAction card={card} />}
    >
      {card.screenshot ? (
        <Link href={appHref(card.id)} tabIndex={-1} aria-hidden="true" className="block border-b border-border">
          <Picture src={card.screenshot.url} shape="banner" />
        </Link>
      ) : null}
    </Tile>
  )
}
