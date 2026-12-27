import { useState } from 'react'
import { useT } from '@/i18n'
import { Button, IconButton } from '../Button'
import { TextField } from '../Fields'
import { Tooltip } from './Tooltip'
import { cn } from '../shadcn/utils'
import { PALETTE } from './palette'
import { CircleXIcon, PlusIcon } from 'lucide-react'

type Props = {
  value: string | null
  none?: string | null
  documentColors?: readonly string[]
  onPick: (color: string | null) => void
  onHighlight?: (color: string | null) => void
}

const HEX = /^#?([0-9a-f]{6})$/i

function Swatch({ color, selected, onPick, onHighlight }: { color: string; selected: boolean; onPick: (color: string) => void; onHighlight?: (color: string | null) => void }) {
  return (
    <Tooltip label={color} placement="top">
      <button
        type="button"
        aria-label={color}
        aria-pressed={selected}
        onClick={() => onPick(color)}
        onMouseEnter={() => onHighlight?.(color)}
        onMouseLeave={() => onHighlight?.(null)}
        onFocus={() => onHighlight?.(color)}
        onBlur={() => onHighlight?.(null)}
        className={cn('size-5 shrink-0 cursor-pointer rounded-full border border-border outline-none focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary', selected && 'outline-2 outline-offset-1 outline-primary')}
        style={{ backgroundColor: color }}
      />
    </Tooltip>
  )
}

export function ColorPicker({ value, none, documentColors = [], onPick, onHighlight }: Props) {
  const t = useT()
  const [hex, setHex] = useState('')
  const parsed = HEX.exec(hex.trim())
  return (
    <div className="flex w-60 flex-col gap-2">
      {none === null ? null : (
        <Button variant="text" compact icon={CircleXIcon} onClick={() => onPick(null)}>
          {none ?? t('rt.picker.none')}
        </Button>
      )}
      <div role="grid" className="grid gap-1">
        {PALETTE.map((row) => (
          <div key={row[0]} role="row" className="flex gap-1">
            {row.map((color) => (
              <Swatch key={color} color={color} selected={value === color} onPick={onPick} onHighlight={onHighlight} />
            ))}
          </div>
        ))}
      </div>
      {documentColors.length > 0 ? (
        <div>
          <p className="mb-1 text-sm text-muted-foreground">{t('rt.picker.document')}</p>
          <div className="flex flex-wrap gap-1">
            {documentColors.map((color) => (
              <Swatch key={color} color={color} selected={value === color} onPick={onPick} onHighlight={onHighlight} />
            ))}
          </div>
        </div>
      ) : null}
      <div className="flex min-w-0 items-end gap-2">
        <span aria-hidden className={cn('mb-0.5 size-7 shrink-0 rounded-full border border-border', !parsed?.[1] && 'bg-transparent')} style={parsed?.[1] ? { backgroundColor: `#${parsed[1]}` } : undefined} />
        <TextField className="min-w-0 flex-1" label={t('rt.picker.custom')} value={hex} onChange={(event) => setHex(event.target.value)} />
        <IconButton icon={PlusIcon} label={t('rt.picker.add')} disabled={!parsed} onClick={() => parsed?.[1] && onPick(`#${parsed[1].toLowerCase()}`)} />
      </div>
    </div>
  )
}
