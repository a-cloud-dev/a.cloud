import type { ComponentProps, ReactNode } from 'react'
import { cn } from '@/ui/cn'

type WorkspaceProps = ComponentProps<'div'> & {
  toolbar?: ReactNode
  status?: ReactNode
}

export function EditorWorkspace({ children, className, toolbar, status, ...container }: WorkspaceProps) {
  return (
    <div {...container} className={cn('flex min-h-0 min-w-0 flex-col bg-background text-foreground', className)}>
      {toolbar}
      {children}
      {status}
    </div>
  )
}

type WorkAreaProps = ComponentProps<'div'> & {
  leading?: ReactNode
  trailing?: ReactNode
}

export function EditorWorkArea({ children, className, leading, trailing, ...area }: WorkAreaProps) {
  return (
    <div {...area} className={cn('flex min-h-0 min-w-0 flex-1', className)}>
      {leading}
      {children}
      {trailing}
    </div>
  )
}

type ToolBarProps = Omit<ComponentProps<'div'>, 'aria-label' | 'role'> & { label: string }

export function EditorToolBar({ label, className, ...toolbar }: ToolBarProps) {
  return (
    <div {...toolbar} role="toolbar" aria-label={label} className={cn('flex h-toolbar min-w-0 shrink-0 items-center gap-0.5 bg-background px-3 print:hidden', className)} />
  )
}

export function EditorStatusBar({ className, ...bar }: ComponentProps<'div'>) {
  return (
    <div {...bar} role="status" className={cn('flex h-dense min-w-0 shrink-0 items-center gap-2 border-t border-border bg-sidebar px-3 text-xs text-muted-foreground tabular-nums print:hidden', className)} />
  )
}
