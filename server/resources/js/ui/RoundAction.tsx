import { useEffect, type ComponentProps } from 'react'
import { roundChanged } from './footRoom'
import { Icon, type LucideIcon } from './Icon'
import { Button as Base } from './shadcn/button'
import { cn } from './shadcn/utils'

type Props = Omit<ComponentProps<'button'>, 'children'> & { icon: LucideIcon; label: string; away?: boolean }

export const ROUND_ACTION_ROOM = "group-data-round-action/shell:after:block group-data-round-action/shell:after:h-20 group-data-round-action/shell:after:shrink-0 group-data-round-action/shell:after:content-['']"

export function RoundAction({ icon, label, away = false, className, ...rest }: Props) {
  useEffect(() => {
    roundChanged()
    return roundChanged
  }, [])
  return (
    <Base type="button" data-slot="round-action" aria-label={label} title={label} className={cn('size-14 rounded-full p-0 shadow-lg transition motion-reduce:transition-none', away && 'pointer-events-none translate-y-24 opacity-0', className)} {...rest}>
      <Icon icon={icon} size={24} />
    </Base>
  )
}
