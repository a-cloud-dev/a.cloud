import { useState } from 'react'
import type { RibbonControl, RibbonTile } from '@a-cloud/ui/ribbon'
import { useT } from '@/i18n'
import { ChevronDownIcon } from 'lucide-react'
import { Icon } from '../Icon'
import { Popover } from '../Popover'
import { ToolbarButton } from '../kit/ToolbarButton'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import { cn } from '../shadcn/utils'
import { grouped } from './entries'
import { useRibbon, useValue } from './values'

type Control = Extract<RibbonControl, { kind: 'gallery' }>

function Sample({ tile }: { tile: RibbonTile }) {
  const { picture } = useRibbon()
  if ('sample' in tile) {
    const style = { fontFamily: tile.font, fontSize: Math.min(16, tile.size ?? 13), fontWeight: tile.bold ? 700 : 400, fontStyle: tile.italic ? 'italic' : undefined, textDecoration: tile.underline ? 'underline' : undefined, color: tile.colour ?? 'black' }
    return (
      <span className="flex min-h-9 w-full flex-1 items-center justify-center overflow-hidden bg-white whitespace-nowrap" style={style}>
        {tile.sample}
      </span>
    )
  }
  if ('file' in tile) return <img src={picture(tile.file)} alt="" className="min-h-0 w-full flex-1 object-contain" />
  if ('colours' in tile) {
    return (
      <span className="flex min-h-9 w-full flex-1 overflow-hidden">
        {tile.colours.map((colour, index) => (
          <span key={index} className="flex-1" style={{ backgroundColor: colour }} />
        ))}
      </span>
    )
  }
  const Glyph = PLUGIN_ICON_GLYPHS[tile.icon]
  return (
    <span className="flex min-h-9 flex-1 items-center">
      <Glyph aria-hidden className="size-6" />
    </span>
  )
}

function Tile({ control, tile, chosen, pick }: { control: Control; tile: RibbonTile; chosen: boolean; pick: (id: string) => void }) {
  const { preview } = useRibbon()
  return (
    <button
      type="button"
      data-ribbon-item
      data-tip={tile.label}
      title={tile.label}
      aria-pressed={chosen}
      onClick={() => pick(tile.id)}
      onMouseEnter={() => preview(control.id, tile.id)}
      onMouseLeave={() => preview(control.id, null)}
      onFocus={() => preview(control.id, tile.id)}
      onBlur={() => preview(control.id, null)}
      className="flex min-h-16 w-18 shrink-0 cursor-pointer flex-col items-center overflow-hidden rounded-sm border border-border text-xs outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40 aria-pressed:border-primary aria-pressed:bg-accent"
    >
      <Sample tile={tile} />
      <span className="w-full shrink-0 truncate px-1 py-0.5 text-muted-foreground">{tile.label}</span>
    </button>
  )
}

export function Tiles({ control, visible }: { control: Control; visible: number }) {
  const { command, preview } = useRibbon()
  const t = useT()
  const state = useValue(control.id)
  const [open, setOpen] = useState(false)
  if (state.hidden) return null
  const pick = (id: string) => {
    preview(control.id, null)
    setOpen(false)
    command(control.id, id)
  }
  const chosen = control.items.findIndex((tile) => tile.id === state.value)
  const from = Math.max(0, chosen - visible + 1)
  return (
    <div role="group" aria-label={state.label ?? control.label} className={cn('flex h-full items-stretch gap-1', state.disabled && 'pointer-events-none opacity-40')}>
      {control.items.slice(from, from + visible).map((tile) => (
        <Tile key={tile.id} control={control} tile={tile} chosen={tile.id === state.value} pick={pick} />
      ))}
      <Popover
        open={open}
        onOpenChange={(next) => { setOpen(next); if (!next) preview(control.id, null) }}
        label={control.label}
        restoreFocus={false}
        size="wide"
        align="end"
        trigger={<ToolbarButton data-ribbon-item data-tip={control.tip ?? control.label} label={t('ribbon.options', { label: control.label })} aria-haspopup="true" disabled={state.disabled} icon={<Icon icon={ChevronDownIcon} size={14} />} className="h-auto min-w-5" />}
      >
        <div className="scroll-thin max-h-80 overflow-y-auto">
          {grouped(control.items).map(({ group, items }) => (
            <div key={group ?? ''}>
              {group ? <p className="my-1 text-xs font-medium text-muted-foreground">{group}</p> : null}
              <div className="flex flex-wrap gap-1">
                {items.map((tile) => (
                  <Tile key={tile.id} control={control} tile={tile} chosen={tile.id === state.value} pick={pick} />
                ))}
              </div>
            </div>
          ))}
        </div>
      </Popover>
    </div>
  )
}
