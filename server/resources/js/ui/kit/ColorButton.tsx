import { useState, type ReactElement } from 'react'
import { glyph, type LucideIcon } from '../Icon'
import { Popover } from '../Popover'
import { cn } from '../shadcn/utils'
import { ColorPicker } from './ColorPicker'
import { ToolbarButton } from './ToolbarButton'

type Props = {
  label: string
  icon: LucideIcon | ReactElement
  value: string | null
  none?: string | null
  disabled?: boolean
  documentColors?: () => readonly string[]
  roving?: { tabIndex: 0 | -1; 'data-roving': string }
  onPick: (color: string | null) => void
}

export function ColorButton({ label, icon, value, none, disabled, documentColors, roving, onPick }: Props) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  return (
    <>
      <ToolbarButton
        {...roving}
        label={label}
        menu
        aria-haspopup="true"
        disabled={disabled}
        icon={
          <span className="relative flex">
            {glyph(icon, 16)}
            <span className={cn('absolute inset-x-0.5 -bottom-0.5 h-1 rounded-sm', value === null && 'border border-border')} style={value === null ? undefined : { backgroundColor: value }} />
          </span>
        }
        onClick={(event) => setAnchor(event.currentTarget)}
      />
      <Popover target={anchor} onOpenChange={() => setAnchor(null)} label={label} restoreFocus={false}>
        <ColorPicker
          value={value}
          none={none}
          documentColors={anchor ? documentColors?.() : undefined}
          onPick={(color) => {
            setAnchor(null)
            onPick(color)
          }}
        />
      </Popover>
    </>
  )
}
