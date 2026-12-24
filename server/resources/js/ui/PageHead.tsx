import { useRef, type ReactNode, type Ref } from 'react'
import { useAppPassed } from './hooks/appBar'
import { usePassed } from './hooks/usePassed'
import { cn } from './shadcn/utils'

type Props = { title: string; leading?: ReactNode; actions?: ReactNode; children?: ReactNode }

const TABS_BELOW = '[&>[data-slot=tabs]]:order-last [&>[data-slot=tabs]]:w-full'

export function PageHead({ title, leading, actions, children }: Props) {
  const ref = useRef<HTMLHeadingElement>(null)
  useAppPassed(usePassed(ref) ? title : null)
  return (
    <header data-slot="page-head" className={cn('flex min-h-control flex-wrap items-center gap-x-3 gap-y-2 pb-4', TABS_BELOW)}>
      {leading}
      <PageTitle ref={ref} className="min-w-0 truncate">{title}</PageTitle>
      {children}
      {actions ? <div className="ml-auto flex max-w-full min-w-0 flex-wrap items-center justify-end gap-2">{actions}</div> : null}
    </header>
  )
}

type TitleProps = {
  ref?: Ref<HTMLHeadingElement>
  children: ReactNode
  size?: 'base' | 'lg' | 'xl'
  live?: boolean
  level?: 'h1' | 'h2'
  className?: string
}

const TITLE_SIZE = {
  base: 'text-base font-semibold',
  lg: 'text-lg leading-6 font-semibold',
  xl: 'text-xl font-semibold tracking-tight',
}

export function PageTitle({ ref, children, size = 'xl', live, level: Level = 'h1', className }: TitleProps) {
  return (
    <Level ref={ref} data-slot="page-title" aria-live={live ? 'polite' : undefined} className={cn(TITLE_SIZE[size], className)}>
      {children}
    </Level>
  )
}
