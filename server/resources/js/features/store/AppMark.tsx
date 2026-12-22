import { PuzzleIcon } from 'lucide-react'
import type { StoreCardView } from '@/types/api'
import { Icon } from '@/ui/Icon'
import { Thumbnail } from '@/ui/Thumbnail'
import { cn } from '@/ui/cn'

const SIZES = { sm: 'size-8', md: 'size-12', lg: 'size-20' }

export function AppMark({ card, size = 'md' }: { card: StoreCardView; size?: keyof typeof SIZES }) {
  if (card.iconUrl) return <Thumbnail src={card.iconUrl} className={cn('shrink-0 object-contain ring-0 dark:brightness-100', SIZES[size])} />
  return (
    <span className={cn('inline-flex shrink-0 items-center justify-center text-primary', SIZES[size])}>
      <Icon icon={PuzzleIcon} size={size === 'sm' ? 24 : 32} />
    </span>
  )
}
