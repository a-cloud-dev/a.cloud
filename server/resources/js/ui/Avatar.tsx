import { forwardRef, type ButtonHTMLAttributes } from 'react'
import { UserIcon } from 'lucide-react'
import { Icon } from './Icon'
import { AVATAR_SIGNALS, AVATAR_BG, signalOf } from './theme/signal'
import { cn } from './shadcn/utils'

export function initialsOf(name: string): string {
  const letters = (text: string) => text.split(/\s+/).flatMap((word) => word.match(/[\p{L}\p{N}]/u)?.[0] ?? [])
  const outside = letters(name.replace(/\([^)]*\)?|\[[^\]]*\]?/g, ' '))
  const found = outside.length > 0 ? outside : letters(name)
  return `${found[0] ?? '?'}${found.length > 1 ? found.at(-1) : ''}`.toUpperCase()
}

type Props = { name: string; id?: number; size?: number; label?: string; src?: string | null; color?: string; square?: boolean }

const DARKEST_FOR_BLACK_TEXT = 0.1791

function readableOn(color: string): '#000000' | '#ffffff' {
  const [red = 0, green = 0, blue = 0] = [1, 3, 5].map((start) => {
    const channel = Number.parseInt(color.slice(start, start + 2), 16) / 255
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue > DARKEST_FOR_BLACK_TEXT ? '#000000' : '#ffffff'
}

export function Avatar({ name, size = 32, label, src, color, square = false }: Props) {
  return (
    <span
      data-slot="avatar"
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      data-initials={src ? undefined : square ? initialsOf(name).slice(0, 1) : initialsOf(name)}
      className={cn('inline-flex shrink-0 items-center justify-center font-semibold select-none before:content-[attr(data-initials)]', square ? (size > 20 ? 'rounded-md' : 'rounded-sm') : 'rounded-full', src ? 'bg-muted' : color ? undefined : AVATAR_BG[signalOf(name, AVATAR_SIGNALS)])}
      style={{ width: size, height: size, fontSize: Math.max(Math.round(size * (square ? 0.55 : 0.4)), 8), ...(color && { backgroundColor: color, color: readableOn(color) }) }}
    >
      {src ? <img src={src} alt="" loading="lazy" decoding="async" className="size-full rounded-full object-cover" /> : null}
    </span>
  )
}

export function NoAvatar({ size = 32, label }: { size?: number; label?: string }) {
  return (
    <span role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : true} className="inline-flex shrink-0 items-center justify-center rounded-full border border-dashed border-input text-muted-foreground" style={{ width: size, height: size }}>
      <Icon icon={UserIcon} size={Math.max(size - 8, 10)} />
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
