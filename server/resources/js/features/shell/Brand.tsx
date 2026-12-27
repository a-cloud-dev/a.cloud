import type { ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { cn } from '@/ui/cn'

export function Brand({ icon, name, href, spoken, short = false }: { icon: ReactNode; name: string; href: string; spoken?: string; short?: boolean }) {
  return (
    <Link href={href} aria-label={spoken ?? name} className={cn('flex h-control shrink-0 items-center gap-2 has-data-wide:gap-5 rounded-md px-2 text-foreground no-underline outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40', !short && 'lg:w-44')}>
      {icon}
      {short ? null : <span className="truncate text-base font-semibold">{name}</span>}
    </Link>
  )
}
