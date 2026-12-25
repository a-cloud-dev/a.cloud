import type { ReactNode } from 'react'
import { Link } from '@inertiajs/react'

export function Brand({ icon, name, href, spoken }: { icon: ReactNode; name: string; href: string; spoken?: string }) {
  return (
    <Link href={href} aria-label={spoken ?? name} className="flex h-control shrink-0 items-center gap-2 has-data-wide:gap-5 rounded-md px-2 text-foreground no-underline outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40 lg:w-44">
      {icon}
      <span className="truncate text-base font-semibold">{name}</span>
    </Link>
  )
}
