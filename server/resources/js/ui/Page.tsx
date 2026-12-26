import type { ReactNode } from 'react'
import { Head } from '@inertiajs/react'
import { PageHead } from './PageHead'
import { ROUND_ACTION_ROOM } from './RoundAction'
import { cn } from './shadcn/utils'

export function PageWidth({ readable, children }: { readable?: boolean; children: ReactNode }) {
  return readable ? <div data-slot="page-width" className="mx-auto w-full max-w-3xl">{children}</div> : children
}

type Props = { readable?: boolean; title?: string; tab?: string; lead?: string; actions?: ReactNode; leading?: ReactNode; children: ReactNode }

export function Page({ readable, title, tab = title, lead, actions, leading, children }: Props) {
  return (
    <div data-slot="page" className="flex h-full min-h-0 flex-col text-foreground">
      <Head title={tab} />
      <div className={cn('scroll-thin min-h-0 flex-1 overflow-y-auto px-4 py-4 md:px-6', ROUND_ACTION_ROOM)}>
        <PageWidth readable={readable}>
          {title ? <PageHead title={title} leading={leading} actions={actions} /> : null}
          {lead ? <p className="mb-4 text-sm text-muted-foreground">{lead}</p> : null}
          {children}
        </PageWidth>
      </div>
    </div>
  )
}
