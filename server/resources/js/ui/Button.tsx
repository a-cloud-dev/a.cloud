import { forwardRef, type ButtonHTMLAttributes, type ReactElement, type ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { Icon, type LucideIcon } from './Icon'
import { isRouterHref } from './linkTarget'
import { Button as Base, type ButtonProps as BaseProps } from './shadcn/button'
import { Tooltip as KitTooltip } from './kit/Tooltip'
import { cn } from './shadcn/utils'

type Variant = 'filled' | 'tonal' | 'outlined' | 'text' | 'danger' | 'raised' | 'fab' | 'neutral' | 'quiet' | 'name' | 'field'

type Tone = 'default' | 'muted' | 'accent' | 'danger'

type OneIcon = { icon?: LucideIcon; endIcon?: never } | { icon?: never; endIcon?: LucideIcon }

type ButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'color'> & OneIcon & {
  variant?: Variant
  align?: 'start' | 'center'
  tone?: Tone
  compact?: boolean
  large?: boolean
  block?: boolean
  square?: boolean
  wrap?: boolean
  flush?: boolean
  href?: string
  download?: boolean
  target?: string
  children?: ReactNode
}

const VARIANTS: Record<Variant, BaseProps['variant']> = {
  filled: 'default',
  danger: 'destructive',
  tonal: 'secondary',
  outlined: 'outline',
  neutral: 'outline',
  raised: 'outline',
  fab: 'outline',
  text: 'ghost',
  quiet: 'ghost',
  name: 'link',
  field: 'outline',
}

const SHAPES: Partial<Record<Variant, string>> = {
  raised: 'h-10 px-4 shadow-xs',
  fab: 'h-10 px-4 shadow-xs',
  name: 'min-w-0 shrink justify-start px-0 text-foreground',
  quiet: 'font-normal text-muted-foreground',
  field: 'bg-background font-normal text-muted-foreground',
}

const TONES: Record<Tone, string> = {
  default: '',
  muted: 'text-muted-foreground',
  accent: 'text-primary [&_svg]:text-current',
  danger: 'text-destructive hover:text-destructive [&_svg]:text-current',
}

const ICON_TONES = {
  default: '',
  accent: 'text-primary hover:text-primary [&_svg]:text-current',
  solid: 'bg-primary text-primary-foreground shadow-raised hover:bg-primary-hover hover:text-primary-foreground [&_svg]:text-current',
  standing: 'text-primary hover:text-primary aria-pressed:bg-transparent aria-pressed:hover:bg-accent [&_svg]:text-current',
  favorite: 'text-signal-amber hover:text-signal-amber aria-pressed:bg-transparent [&_svg]:text-current',
}

type AnchorProps = { href: string; download?: boolean; target?: string; 'aria-label'?: string; children: ReactNode }

function Anchor({ href, download, target, children, ...rest }: AnchorProps) {
  if (isRouterHref(href, { download, target })) {
    return (
      <Link href={href} {...rest}>
        {children}
      </Link>
    )
  }
  return (
    <a href={href} download={download} target={target} rel={target === '_blank' ? 'noopener noreferrer' : undefined} {...rest}>
      {children}
    </a>
  )
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = 'text', icon, endIcon, align = 'center', tone = 'default', compact, large, block, square, wrap, flush, href, download, target, children, type = 'button', className, ...rest },
  ref,
) {
  const classes = cn(block && 'w-full', align === 'start' && !square && 'justify-start gap-2 px-2', SHAPES[variant], TONES[tone], large && 'h-10', square && 'w-control px-0 text-md', wrap && 'h-auto justify-start py-2 text-left whitespace-normal', flush && '-ml-2', className)
  const size = compact ? 'sm' : 'default'
  const bare = VARIANTS[variant] === 'ghost' && !square && !flush && align === 'center'
  const edge = bare ? (compact ? 'compact' : 'text') : undefined
  const content = (
    <>
      {icon ? <Icon icon={icon} size={16} /> : null}
      {children}
      {endIcon ? <Icon icon={endIcon} size={16} /> : null}
    </>
  )
  if (href) {
    return (
      <Base asChild data-edge={edge} variant={VARIANTS[variant]} size={size} className={classes}>
        <Anchor href={href} download={download} target={target} aria-label={rest['aria-label']}>
          {content}
        </Anchor>
      </Base>
    )
  }
  return (
    <Base ref={ref} data-edge={edge} type={type} variant={VARIANTS[variant]} size={size} className={classes} {...rest}>
      {content}
    </Base>
  )
})

type TipProps = { label: ReactNode; shortcut?: string; align?: 'start' | 'center' | 'end'; side?: 'top' | 'bottom' | 'left' | 'right'; children: ReactElement }

export function Tip({ label, shortcut, align = 'center', side = 'bottom', children }: TipProps) {
  return (
    <KitTooltip label={label} shortcut={shortcut} placement={side} align={align}>
      {children}
    </KitTooltip>
  )
}

type IconButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'color'> & {
  icon: LucideIcon
  label: string
  shortcut?: string
  filled?: boolean
  small?: boolean
  tone?: keyof typeof ICON_TONES
  tipAlign?: 'start' | 'center' | 'end'
  tip?: boolean
  count?: number
  dot?: boolean
}

const MOST_SHOWN = 99

function Count({ of, small = false }: { of?: number; small?: boolean }) {
  if (!of) return null
  return (
    <span aria-hidden="true" className={cn('pointer-events-none absolute min-w-4 rounded-full bg-primary px-1 text-center text-[10px] leading-4 font-semibold text-primary-foreground tabular-nums', small ? '-top-1.5 -right-1.5' : 'top-0 left-4')}>
      {of > MOST_SHOWN ? `${MOST_SHOWN}+` : of}
    </span>
  )
}

export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(function IconButton(
  { icon, label, shortcut, filled, small, tone = 'default', className, tipAlign = 'center', tip = true, dot, count, type = 'button', ...rest },
  ref,
) {
  const button = (
    <Base ref={ref} data-edge={small ? 'small-icon' : 'icon'} type={type} variant="ghost" size={small ? 'icon-sm' : 'icon'} aria-label={count ? `${label}, ${count}` : label} className={cn(ICON_TONES[tone], (dot || count) && 'relative', className)} {...rest}>
      <Icon icon={icon} filled={filled} size={small ? 16 : 18} />
      {dot ? <span aria-hidden="true" data-slot="button-dot" className="absolute top-1 right-1 size-2 rounded-full bg-primary ring-2 ring-sidebar" /> : null}
      <Count of={count} small={small} />
    </Base>
  )
  return tip ? (
    <Tip label={label} shortcut={shortcut} align={tipAlign}>
      {button}
    </Tip>
  ) : (
    button
  )
})

type IconLinkProps = { href: string; icon: LucideIcon; label: string; download?: boolean; target?: string; count?: number }

export function IconLink({ href, icon, label, download, target, count }: IconLinkProps) {
  return (
    <Tip label={label}>
      <Base asChild variant="ghost" size="icon" className={count ? 'relative' : undefined}>
        <Anchor href={href} download={download} target={target} aria-label={count ? `${label}, ${count}` : label}>
          <Icon icon={icon} size={18} />
          <Count of={count} />
        </Anchor>
      </Base>
    </Tip>
  )
}
