import type { StoreCardView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { PageTitle } from '@/ui/AppHeader'
import { Card } from '@/ui/Card'
import { Picture } from '@/ui/Picture'
import { cn } from '@/ui/cn'
import { AppMark } from './AppMark'
import { appHref, CardAction } from './CardAction'

export function Highlight({ card, level }: { card: StoreCardView; level: 'h1' | 'h2' }) {
  const t = useT()
  return (
    <Card label={card.name} flush className="overflow-hidden bg-selected">
      <div className={cn('grid min-w-0 items-center gap-6 p-4 md:p-8', card.screenshot && 'lg:grid-cols-2')}>
        <div className="flex min-w-0 flex-col items-start gap-3">
          <AppMark card={card} size="lg" />
          <PageTitle level={level}>{card.name}</PageTitle>
          <p className="max-w-120 text-base text-muted-foreground">{card.summary}</p>
          <div className="flex flex-wrap gap-2">
            <CardAction card={card} primary />
            <Button variant="outlined" href={appHref(card.id)} aria-label={`${t('store.more')}: ${card.name}`}>
              {t('store.more')}
            </Button>
          </div>
        </div>
        {card.screenshot ? <Picture src={card.screenshot.url} alt={card.screenshot.alt} framed /> : null}
      </div>
    </Card>
  )
}
