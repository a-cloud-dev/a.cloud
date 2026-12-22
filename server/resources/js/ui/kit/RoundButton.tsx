import { forwardRef, type ButtonHTMLAttributes } from 'react'
import { Tip } from '../Button'
import { Icon, type LucideIcon } from '../Icon'
import { cn } from '../shadcn/utils'

type Tone = 'neutral' | 'alert' | 'danger' | 'active'

type Props = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'color'> & {
  icon: LucideIcon
  label: string
  tone?: Tone
  wide?: boolean
  pressed?: boolean
}

const TONES: Record<Tone, string> = {
  neutral: 'bg-muted text-foreground hover:bg-accent',
  active: 'bg-selected text-selected-foreground',
  alert: 'bg-destructive/15 text-destructive',
  danger: 'bg-destructive text-destructive-foreground hover:bg-destructive-hover',
}

export const RoundButton = forwardRef<HTMLButtonElement, Props>(function RoundButton({ icon, label, tone = 'neutral', wide, pressed, type = 'button', className, ...rest }, ref) {
  return (
    <Tip label={label} side="top">
      <button
        ref={ref}
        type={type}
        data-slot="round-button"
        aria-label={label}
        aria-pressed={pressed}
        className={cn('inline-flex h-12 cursor-pointer items-center justify-center outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background disabled:opacity-40', wide ? 'w-18 rounded-lg' : 'w-12 rounded-full', TONES[tone], className)}
        {...rest}
      >
        <Icon icon={icon} size={22} />
      </button>
    </Tip>
  )
})
