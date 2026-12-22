import { Icon } from '../Icon'
import { UsersRoundIcon } from 'lucide-react'

export function GroupBadge({ size = 32 }: { size?: number }) {
  return (
    <span className="inline-flex shrink-0 items-center justify-center rounded-full bg-muted text-muted-foreground" style={{ width: size, height: size }}>
      <Icon icon={UsersRoundIcon} size={size / 2} />
    </span>
  )
}
