import { useState } from 'react'
import type { RibbonSmall } from '@a-cloud/ui/ribbon'
import { useT } from '@/i18n'
import { ChevronDownIcon } from 'lucide-react'
import { Icon } from '../Icon'
import { Popover } from '../Popover'
import { ToolbarButton } from '../kit/ToolbarButton'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import { Swatches } from './Swatches'
import { useRibbon, useValue } from './values'

type Control = Extract<RibbonSmall, { kind: 'colour' }>

export function Hue({ control }: { control: Control }) {
  const { command, preview } = useRibbon()
  const t = useT()
  const state = useValue(control.id)
  const [open, setOpen] = useState(false)
  const [picked, setLast] = useState<string>()
  const last = picked ?? control.swatches[0]?.colour ?? ''
  if (state.hidden) return null
  const Glyph = PLUGIN_ICON_GLYPHS[control.icon]
  const label = state.label ?? control.label
  const pick = (colour: string) => {
    preview(control.id, null)
    setOpen(false)
    if (colour) setLast(colour)
    command(control.id, colour)
  }
  return (
    <span role="group" aria-label={label} className="inline-flex items-center">
      <ToolbarButton
        data-ribbon-item
        data-tip={control.tip ?? control.label}
        label={label}
        shortcut={control.shortcut}
        disabled={state.disabled}
        className="h-7 min-w-7 rounded-r-none"
        icon={
          <span className="flex flex-col items-center gap-px">
            <Glyph aria-hidden className="size-3.5" />
            <span data-slot="last-colour" className="h-1.5 w-4 rounded-xs border border-subtle/60" style={{ backgroundColor: last }} />
          </span>
        }
        onClick={() => command(control.id, last)}
      />
      <Popover
        open={open}
        onOpenChange={(next) => { setOpen(next); if (!next) preview(control.id, null) }}
        label={label}
        restoreFocus={false}
        trigger={<ToolbarButton data-ribbon-item label={t('ribbon.options', { label: label })} aria-haspopup="true" disabled={state.disabled} icon={<Icon icon={ChevronDownIcon} size={12} />} className="h-7 min-w-4 rounded-l-none" />}
      >
        <Swatches id={control.id} label={label} palette={control} value={state.value} pick={pick} />
      </Popover>
    </span>
  )
}
