import { forwardRef, type ButtonHTMLAttributes } from 'react'
import { AVATAR_SIGNALS, AVATAR_BG, signalOf } from './theme/signal'
import { cn } from './shadcn/utils'

export function initialsOf(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean)
  const first = parts[0]?.[0] ?? '?'
  const last = parts.length > 1 ? (parts[parts.length - 1]?.[0] ?? '') : ''
  return `${first}${last}`.toUpperCase()
}

type Props = { name: string; id?: number; size?: number; label?: string; src?: string | null }

export function Avatar({ name, size = 32, label, src }: Props) {
  return (
    <span
      data-slot="avatar"
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      data-initials={src ? undefined : initialsOf(name)}
      className={cn('inline-flex shrink-0 items-center justify-center rounded-full font-semibold select-none before:content-[attr(data-initials)]', src ? 'bg-muted' : AVATAR_BG[signalOf(name, AVATAR_SIGNALS)])}
      style={{ width: size, height: size, fontSize: Math.max(Math.round(size * 0.4), 8) }}
    >
      {src ? <img src={src} alt="" loading="lazy" decoding="async" className="size-full rounded-full object-cover" /> : null}
    </span>
  )
}

export function avatarUrl(id: number, version: number | null | undefined): string | null {
  return version ? `/avatars/${id}?v=${version}` : null
}

type ButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children' | 'id'> & { name: string; id?: number; size?: number; label: string; src?: string | null }

export const AvatarButton = forwardRef<HTMLButtonElement, ButtonProps>(function AvatarButton({ name, id, size = 24, label, className, type = 'button', src, ...rest }, ref) {
  return (
    <button ref={ref} type={type} aria-label={label} data-slot="avatar-button" className={cn('inline-flex cursor-pointer rounded-full p-1 outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40', className)} {...rest}>
      <Avatar name={name} id={id} size={size} src={src} />
    </button>
  )
})
