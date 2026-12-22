import type { ReactNode } from 'react'
import { cn } from './shadcn/utils'

type Props = {
  title: string
  leading?: ReactNode
  heading?: 'h1' | 'h2'
  live?: boolean
  sticky?: boolean
  gap?: 'tight' | 'normal'
  actions?: ReactNode
  children?: ReactNode
}

export function AppHeader({ title, leading, heading: Heading = 'h1', live, sticky, gap = 'tight', actions, children }: Props) {
  return (
    <header data-slot="app-header" className={cn('flex h-toolbar shrink-0 items-center border-b border-border bg-background px-4 md:px-6', gap === 'tight' ? 'gap-2' : 'gap-3', sticky && 'sticky top-0 z-10')}>
      {leading}
      <Heading aria-live={live ? 'polite' : undefined} className="min-w-0 truncate text-base font-semibold">
        {title}
      </Heading>
      {children}
      {actions ? <div className="ml-auto flex shrink-0 items-center gap-2">{actions}</div> : null}
    </header>
  )
}

type TitleProps = {
  children: ReactNode
  size?: 'base' | 'md' | 'lg' | 'xl'
  live?: boolean
  level?: 'h1' | 'h2'
  className?: string
}

const TITLE_SIZE = {
  base: 'text-base font-semibold',
  md: 'text-md font-semibold',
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
