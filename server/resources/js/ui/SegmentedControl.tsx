import type { ReactElement } from 'react'
import { glyph, type LucideIcon } from './Icon'
import { Tip } from './Button'
import { ToggleGroup, ToggleGroupItem } from './shadcn/toggle-group'
import { cn } from './shadcn/utils'

export type SegmentedItem = { id: string; label: string; icon?: LucideIcon | ReactElement; shortcut?: string }

type Props<T extends string> = { items: readonly (SegmentedItem & { id: T })[]; value: T; onChange: (id: T) => void; label: string; block?: boolean; iconOnly?: boolean; className?: string }

export function SegmentedControl<T extends string>({ items, value, onChange, label, block, iconOnly, className }: Props<T>) {
  return (
    <ToggleGroup
      type="single"
      data-slot="segmented-control"
      aria-label={label}
      value={value}
      onValueChange={(next) => {
        const match = items.find((item) => item.id === next)
        if (match) onChange(match.id)
      }}
      className={cn(block && 'flex w-full', className)}
    >
      {items.map((item) => {
        const segment = (
          <ToggleGroupItem value={item.id} aria-label={item.label} className={cn(block && 'flex-1 justify-center', iconOnly && 'w-8 justify-center px-0')}>
            {glyph(item.icon, 16)}
            {iconOnly ? null : <span>{item.label}</span>}
          </ToggleGroupItem>
        )
        return item.shortcut || iconOnly ? (
          <Tip key={item.id} label={item.shortcut ? `${item.label} (${item.shortcut})` : item.label}>
            {segment}
          </Tip>
        ) : (
          <span key={item.id} className="contents">
            {segment}
          </span>
        )
      })}
    </ToggleGroup>
  )
}
