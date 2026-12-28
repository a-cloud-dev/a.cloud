import type { ReactNode } from 'react'
import { useT } from '@/i18n'
import { useAppBar } from '@/ui/appBar'
import { slotTarget, TOP_SLOT } from '@/ui/slot'

const topSlot = slotTarget(TOP_SLOT)

export function SkipLink() {
  const t = useT()
  return (
    <a href="#main" className="sr-only rounded-sm bg-primary px-4 py-3 text-primary-foreground no-underline focus:not-sr-only focus:absolute focus:top-2 focus:left-4 focus:z-1400">
      {t('app.skip')}
    </a>
  )
}

export function TopBar({ children, busy }: { children: ReactNode; busy?: boolean }) {
  const { covered } = useAppBar()
  return (
    <header data-tw className="relative flex h-toolbar shrink-0 items-center gap-1 border-b border-border bg-sidebar pr-3 pl-2 sm:gap-2">
      <div inert={covered} className="contents">
        {children}
      </div>
      <div ref={topSlot} className="absolute inset-0 z-20 flex items-center bg-background px-2 empty:hidden" />
      {busy ? (
        <span role="progressbar" className="absolute inset-x-0 bottom-0 h-0.5 overflow-hidden">
          <span className="block h-full w-2/5 animate-progress bg-primary" />
        </span>
      ) : null}
    </header>
  )
}

export function BarEnd({ children }: { children: ReactNode }) {
  return <div className="ml-auto flex items-center gap-1">{children}</div>
}
