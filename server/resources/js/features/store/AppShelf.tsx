import type { StoreCardView } from '@/types/api'
import { TileGrid } from '@/ui/kit/TileGrid'
import { AppTile } from './AppTile'

export function AppShelf({ cards }: { cards: readonly StoreCardView[] }) {
  const pictured = cards.filter((card) => card.screenshot)
  const plain = cards.filter((card) => !card.screenshot)
  return (
    <div className="flex min-w-0 flex-col gap-3">
      {[pictured, plain].map((group, index) =>
        group.length === 0 ? null : (
          <TileGrid key={index} size="wide">
            {group.map((card) => (
              <AppTile key={card.id} card={card} />
            ))}
          </TileGrid>
        ),
      )}
    </div>
  )
}
