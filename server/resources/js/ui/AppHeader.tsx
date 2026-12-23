import type { ReactNode, Ref } from 'react'
import { cn } from './shadcn/utils'

type Props = {
  title: string
  leading?: ReactNode
  heading?: 'h1' | 'h2'
  live?: boolean
  sticky?: boolean
  gap?: 'tight' | 'normal'
  actions?: ReactNode
  wrap?: boolean
  ref?: Ref<HTMLElement>
  children?: ReactNode
}

export function AppHeader({ title, leading, heading: Heading = 'h1', live, sticky, gap = 'tight', actions, wrap, ref, children }: Props) {
  return (
    <header ref={ref} data-slot="app-header" className={cn('flex h-toolbar shrink-0 items-center border-b border-border bg-background px-4 md:px-6', gap === 'tight' ? 'gap-2' : 'gap-3', sticky && 'sticky top-0 z-10', wrap && 'h-auto min-h-toolbar flex-wrap py-1')}>
      {leading}
      <Heading data-slot="header-title" aria-live={live ? 'polite' : undefined} className="min-w-0 truncate text-base font-semibold">
        {title}
      </Heading>
      {children}
      {actions ? <div className={cn('ml-auto flex items-center gap-2', wrap ? 'max-w-full min-w-0 flex-wrap justify-end' : 'shrink-0')}>{actions}</div> : null}
    </header>
  )
}

type TitleProps = {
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

export function PageTitle({ children, size = 'xl', live, level: Level = 'h1', className }: TitleProps) {
  return (
    <Level data-slot="page-title" aria-live={live ? 'polite' : undefined} className={cn(TITLE_SIZE[size], className)}>
      {children}
    </Level>
  )
}
