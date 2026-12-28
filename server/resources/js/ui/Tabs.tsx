import type { ReactNode } from 'react'
import { useTabInSight } from './hooks/useTabInSight'
import { FADES_ON, useScrollReach } from './hooks/useScrollReach'
import { Tabs as Root, TabsList, TabsTrigger } from './shadcn/tabs'
import { cn } from './shadcn/utils'

type TabItem = { id: string; label: string; testId?: string; color?: string | null }

type Props = {
  value: string
  tabs: readonly TabItem[]
  onChange: (id: string) => void
  label?: string
  height?: 'dense' | 'row' | 'toolbar' | 'fill'
  divided?: boolean
  stretch?: boolean
  fill?: boolean
  leading?: ReactNode
  renderTab?: (tab: TabItem, element: ReactNode) => ReactNode
  children?: ReactNode
}

const HEIGHTS = { dense: 'h-dense', row: 'h-row px-2', toolbar: 'h-toolbar px-2', fill: 'h-full' }

export function Tabs({ value, tabs, onChange, label, height = 'row', divided = true, stretch = false, fill = false, leading, renderTab, children }: Props) {
  const { ref, reach } = useScrollReach<HTMLDivElement>(tabs.length)
  useTabInSight(ref, `${value} ${JSON.stringify(tabs)}`)
  return (
    <Root value={value} onValueChange={onChange} className={cn('min-w-0 gap-0', fill && 'min-h-0 flex-1', height === 'fill' && 'h-full')}>
      <TabsList ref={ref} aria-label={label} className={cn('shrink-0', HEIGHTS[height], divided && 'border-b border-border', reach.forward && FADES_ON)}>
        {leading ? <span className="flex items-center">{leading}</span> : null}
        {tabs.map((tab) => {
          const element = (
            <TabsTrigger key={tab.id} value={tab.id} {...(children ? {} : { 'aria-controls': undefined })} data-testid={tab.testId} className={cn('h-full', stretch && 'flex-1 justify-center')}>
              {tab.color ? <span aria-hidden className="mr-1.5 size-2 rounded-sm" style={{ backgroundColor: tab.color }} /> : null}
              {tab.label}
            </TabsTrigger>
          )
          return renderTab ? renderTab(tab, element) : element
        })}
      </TabsList>
      {children}
    </Root>
  )
}
