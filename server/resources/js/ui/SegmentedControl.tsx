import type { ReactElement } from 'react'
import { ToggleGroup } from 'radix-ui'
import { glyph, type LucideIcon } from './Icon'
import { Tip } from './Button'
import { cn } from './shadcn/utils'

export type SegmentedItem = { id: string; label: string; icon?: LucideIcon | ReactElement; shortcut?: string }

type Props<T extends string> = { items: readonly (SegmentedItem & { id: T })[]; value: T; onChange: (id: T) => void; label: string; block?: boolean; compactOnPhone?: boolean; selectedTone?: 'neutral' | 'accent'; className?: string }

const itemClass =
  'inline-flex h-dense cursor-pointer items-center gap-1.5 rounded-sm border border-transparent px-2 text-sm font-medium whitespace-nowrap text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 aria-checked:border-border aria-checked:bg-background aria-checked:text-foreground aria-checked:shadow-xs'

export function SegmentedControl<T extends string>({ items, value, onChange, label, block, compactOnPhone, selectedTone = 'neutral', className }: Props<T>) {
  return (
    <ToggleGroup.Root
      type="single"
      data-slot="segmented-control"
      aria-label={label}
      value={value}
      onValueChange={(next) => {
        const match = items.find((item) => item.id === next)
        if (match) onChange(match.id)
      }}
      className={cn('inline-flex h-control max-w-full items-center gap-0.5 overflow-x-auto rounded-md bg-muted p-0.5', block && 'flex w-full', className)}
    >
      {items.map((item) => {
        const segment = (
          <ToggleGroup.Item value={item.id} aria-label={item.label} aria-keyshortcuts={item.shortcut} className={cn(itemClass, block && 'flex-1 justify-center', selectedTone === 'accent' && 'aria-checked:border-transparent aria-checked:bg-selected aria-checked:text-selected-foreground aria-checked:shadow-none')}>
            {glyph(item.icon, 16)}
            <span className={compactOnPhone && item.icon ? 'sr-only sm:not-sr-only' : undefined}>{item.label}</span>
          </ToggleGroup.Item>
        )
        return item.shortcut ? (
          <Tip key={item.id} label={`${item.label} (${item.shortcut})`}>
            {segment}
          </Tip>
        ) : (
          <span key={item.id} className="contents">
            {segment}
          </span>
        )
      })}
    </ToggleGroup.Root>
  )
}
