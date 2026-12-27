import type { ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { cn } from '../shadcn/utils'

type ToolsPlace = 'above' | 'below' | { at: HTMLElement | null }

export type Room = { fills?: boolean; tools?: ToolsPlace }

type Props = Room & { className?: string; children: ReactNode }

export function ToolsFrame({ tools = 'above', fills = false, className, children }: Props) {
  if (typeof tools === 'object') return tools.at ? createPortal(<div data-typing-area>{children}</div>, tools.at) : null
  const above = tools === 'above'
  return <div className={cn('z-10 border-border bg-background', above ? 'order-first border-b' : 'border-t', className, fills && cn('sticky bg-popover', above ? '-top-3' : '-bottom-3'))}>{children}</div>
}
