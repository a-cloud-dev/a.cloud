import { forwardRef, type ButtonHTMLAttributes, type ReactElement, type ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { Icon, type LucideIcon } from './Icon'
import { isRouterHref } from './linkTarget'
import { Button as Base, type ButtonProps as BaseProps } from './shadcn/button'
import { Tooltip as KitTooltip } from './kit/Tooltip'
import { cn } from './shadcn/utils'

type Variant = 'filled' | 'tonal' | 'outlined' | 'text' | 'danger' | 'raised' | 'fab' | 'neutral' | 'quiet'

type ButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'color'> & {
  variant?: Variant
  icon?: LucideIcon
  endIcon?: LucideIcon
  align?: 'start' | 'center'
  compact?: boolean
  block?: boolean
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
}

type AnchorProps = { href: string; download?: boolean; target?: string; children: ReactNode }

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
  { variant = 'text', icon, endIcon, align = 'center', compact, block, href, download, target, children, type = 'button', className, ...rest },
  ref,
) {
  const raised = variant === 'raised' || variant === 'fab'
  const classes = cn(block && 'w-full', align === 'start' && 'justify-start', raised && 'h-10 px-4 shadow-xs', className)
  const size = compact ? 'sm' : 'default'
  const content = (
    <>
      {icon ? <Icon icon={icon} size={16} /> : null}
      {children}
      {endIcon ? <Icon icon={endIcon} size={16} /> : null}
    </>
  )
  if (href) {
    return (
      <Base asChild variant={VARIANTS[variant]} size={size} className={classes}>
        <Anchor href={href} download={download} target={target}>
          {content}
        </Anchor>
      </Base>
    )
  }
  return (
    <Base ref={ref} type={type} variant={VARIANTS[variant]} size={size} className={classes} {...rest}>
      {content}
    </Base>
  )
})

type TipProps = { label: ReactNode; align?: 'start' | 'center' | 'end'; side?: 'top' | 'bottom' | 'left' | 'right'; children: ReactElement }

export function Tip({ label, align = 'center', side = 'bottom', children }: TipProps) {
  return (
    <KitTooltip label={label} placement={side} align={align}>
      {children}
    </KitTooltip>
  )
}

type IconButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'color'> & {
  icon: LucideIcon
  label: string
  filled?: boolean
  small?: boolean
  tipAlign?: 'start' | 'center' | 'end'
  tip?: boolean
  dot?: boolean
}

export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(function IconButton(
  { icon, label, filled, small, tipAlign = 'center', tip = true, dot, type = 'button', className, ...rest },
  ref,
) {
  const button = (
    <Base ref={ref} type={type} variant="ghost" size={small ? 'icon-sm' : 'icon'} aria-label={label} className={cn(dot && 'relative', className)} {...rest}>
      <Icon icon={icon} filled={filled} size={small ? 16 : 18} />
      {dot ? <span aria-hidden="true" data-slot="button-dot" className="absolute top-1 right-1 size-2 rounded-full bg-primary ring-2 ring-sidebar" /> : null}
    </Base>
  )
  return tip ? (
    <Tip label={label} align={tipAlign}>
      {button}
    </Tip>
  ) : (
    button
  )
})

type IconLinkProps = { href: string; icon: LucideIcon; label: string; download?: boolean; target?: string }

export function IconLink({ href, icon, label, download, target }: IconLinkProps) {
  return (
    <Tip label={label}>
      <Base asChild variant="ghost" size="icon">
        <Anchor href={href} download={download} target={target} aria-label={label}>
          <Icon icon={icon} size={18} />
        </Anchor>
      </Base>
    </Tip>
  )
}
