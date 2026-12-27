import type { ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { isOutside } from '@a-cloud/ui/outside'
import { OutsideLink } from '../OutsideLink'
import { cn } from '../shadcn/utils'

export function Properties({ children, label, top }: { children: ReactNode; label?: string; top?: boolean }) {
  return (
    <dl aria-label={label} data-slot="properties" className={cn('m-0 grid grid-cols-[minmax(6rem,8rem)_1fr] gap-x-2 has-[[data-slot=field]]:gap-y-1 max-sm:grid-cols-[minmax(5rem,7rem)_1fr]', top ? 'items-start' : 'items-center')}>
      {children}
    </dl>
  )
}

const LINK = 'min-w-0 rounded-sm text-foreground underline-offset-2 outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/40'

function Linked({ href, children }: { href: string; children: ReactNode }) {
  const Anchor = isOutside(href) ? OutsideLink : Link
  return (
    <Anchor href={href} className={LINK}>
      {children}
    </Anchor>
  )
}

export function Property({ label, children, href, after }: { label: ReactNode; children: ReactNode; href?: string | null; after?: ReactNode }) {
  return (
    <>
      <dt className="flex h-control items-center truncate text-sm text-muted-foreground">{label}</dt>
      <dd data-slot="property-value" className="m-0 flex min-h-control min-w-0 items-center gap-1 text-sm">
        {href ? <Linked href={href}>{children}</Linked> : children}
        {after}
      </dd>
    </>
  )
}
