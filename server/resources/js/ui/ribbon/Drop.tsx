import { useState, type MouseEvent, type ReactElement } from 'react'
import type { RibbonItem, RibbonSmall } from '@a-cloud/ui/ribbon'
import { useT } from '@/i18n'
import { Menu } from '../Menu'
import { Popover } from '../Popover'
import { gridKeys } from '../dom/gridKeys'
import { GridPicker } from '../kit/GridPicker'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import { cn } from '../shadcn/utils'
import { grouped, menuEntries } from './entries'
import { Swatches } from './Swatches'
import { useRibbon, useValue } from './values'

type Control = Extract<RibbonSmall, { kind: 'menu' | 'split' }>

const CELLS = 9

function Picture({ item }: { item: RibbonItem }) {
  const Glyph = item.icon === undefined ? undefined : PLUGIN_ICON_GLYPHS[item.icon]
  if (item.swatch) return <span aria-hidden className="size-4 shrink-0 rounded-xs border border-border" style={{ backgroundColor: item.swatch }} />
  if (item.sample) return <span aria-hidden className="min-w-4 shrink-0 text-center">{item.sample}</span>
  return Glyph ? <Glyph aria-hidden className="size-4 shrink-0 text-muted-foreground" /> : null
}

type RowsProps = { control: Control; off: readonly string[]; chosen: string | undefined; pick: (value: string) => void }

function Entries({ control, off, chosen, pick }: RowsProps) {
  const { preview } = useRibbon()
  const keys = gridKeys(control.grid ? CELLS : 1)
  return grouped(control.menu ?? []).map(({ group, items }, index) => (
    <div key={group ?? index} role="group" aria-label={group ?? control.label}>
      {group ? <p className="px-2 pt-1.5 pb-1 text-xs font-medium text-muted-foreground">{group}</p> : null}
      <div className={control.grid ? 'grid grid-cols-9 gap-0.5' : 'flex flex-col'} onKeyDown={keys}>
        {items.map((item) => (
          <button
            key={item.id}
            type="button"
            aria-label={item.label}
            title={control.grid ? item.label : undefined}
            aria-pressed={chosen === undefined ? undefined : chosen === item.id}
            disabled={off.includes(item.id)}
            onClick={() => pick(item.id)}
            onMouseEnter={() => preview(control.id, item.id)}
            onMouseLeave={() => preview(control.id, null)}
            onFocus={() => preview(control.id, item.id)}
            onBlur={() => preview(control.id, null)}
            className={cn('flex min-h-7 cursor-pointer items-center gap-2 rounded-sm text-sm outline-none hover:bg-accent focus-visible:bg-accent disabled:pointer-events-none disabled:opacity-40 aria-pressed:bg-accent', control.grid ? 'size-7 justify-center' : 'px-2 text-left', item.separator && !control.grid && 'border-t border-border')}
          >
            <Picture item={item} />
            {control.grid ? (item.sample || item.icon || item.swatch ? null : item.label) : <span className="flex-1 truncate">{item.label}</span>}
            {!control.grid && item.shortcut ? <kbd className="font-sans text-xs text-muted-foreground">{item.shortcut}</kbd> : null}
          </button>
        ))}
      </div>
    </div>
  ))
}

export function Drop({ control, trigger }: { control: Control; trigger: ReactElement<{ onClick?: (event: MouseEvent<HTMLElement>) => void }> }) {
  const { command, preview } = useRibbon()
  const t = useT()
  const state = useValue(control.id)
  const [open, setOpen] = useState(false)
  const off = state.off ?? []
  const pick = (value: string) => {
    preview(control.id, null)
    setOpen(false)
    command(control.id, value)
  }
  const rich = control.colours ?? control.squares ?? control.grid ?? control.menu?.some((item) => item.sample ?? item.swatch)
  if (!rich) {
    const entries = menuEntries(control.menu ?? [], { chosen: state.value, off, pick: (value) => command(control.id, value), preview: (value) => preview(control.id, value) })
    return <Menu restoreFocus={false} trigger={trigger} entries={entries} />
  }
  const change = (next: boolean) => {
    setOpen(next)
    if (!next) preview(control.id, null)
  }
  return (
    <Popover open={open} onOpenChange={change} label={control.label} restoreFocus={false} trigger={trigger}>
      <div className="scroll-thin flex max-h-(--radix-popover-content-available-height) flex-col gap-1 overflow-y-auto">
        {control.squares ? (
          <GridPicker
            columns={control.squares.columns}
            rows={control.squares.rows}
            caption={(rows, columns) => t('ribbon.size', { columns, rows })}
            onHighlight={(size) => preview(control.id, size ? `${size.columns}x${size.rows}` : null)}
            onPick={(rows, columns) => pick(`${columns}x${rows}`)}
          />
        ) : null}
        {control.colours ? <Swatches id={control.id} label={control.label} palette={control.colours} value={state.value} pick={pick} /> : null}
        <Entries control={control} off={off} chosen={state.value} pick={pick} />
      </div>
    </Popover>
  )
}
