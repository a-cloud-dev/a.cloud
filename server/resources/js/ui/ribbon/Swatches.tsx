import { useState } from 'react'
import type { RibbonSmall } from '@a-cloud/ui/ribbon'
import { Button } from '../Button'
import { TextField } from '../Fields'
import { useGridKeys } from '../hooks/useGridKeys'
import { grouped } from './entries'
import { useRibbon } from './values'

export type Palette = Omit<Extract<RibbonSmall, { kind: 'colour' }>, 'kind' | 'icon' | 'id' | 'label'>

const HEX = /^#?([0-9a-f]{6})$/i
const COLUMNS = 8

type Props = { id: string; label: string; palette: Palette; value: string | undefined; pick: (colour: string) => void }

export function Swatches({ id, label, palette, value, pick }: Props) {
  const { preview } = useRibbon()
  const keys = useGridKeys(COLUMNS)
  const [hex, setHex] = useState('')
  const typed = HEX.exec(hex.trim())?.[1]
  return (
    <div className="flex w-56 flex-col gap-2">
      {palette.none ? (
        <Button variant="text" compact onClick={() => pick('')}>
          {palette.none}
        </Button>
      ) : null}
      {grouped(palette.swatches).map(({ group, items }) => (
        <div key={group ?? ''} role="group" aria-label={group ?? label}>
          {group ? <p className="mb-1 text-xs font-medium text-muted-foreground">{group}</p> : null}
          <div className="grid grid-cols-8 gap-1" onKeyDown={keys}>
            {items.map((swatch) => (
              <button
                key={swatch.colour + swatch.label}
                type="button"
                aria-label={swatch.label}
                title={swatch.label}
                aria-pressed={value === swatch.colour}
                onClick={() => pick(swatch.colour)}
                onMouseEnter={() => preview(id, swatch.colour)}
                onMouseLeave={() => preview(id, null)}
                onFocus={() => preview(id, swatch.colour)}
                onBlur={() => preview(id, null)}
                className="size-6 cursor-pointer rounded-sm border border-border outline-none focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary aria-pressed:outline-2 aria-pressed:outline-primary"
                style={{ backgroundColor: swatch.colour }}
              />
            ))}
          </div>
        </div>
      ))}
      {palette.custom ? (
        <form
          onSubmit={(event) => {
            event.preventDefault()
            if (typed) pick(`#${typed.toLowerCase()}`)
          }}
        >
          <TextField label={palette.custom} placeholder="#1a73e8" maxLength={7} value={hex} onChange={(event) => setHex(event.target.value)} />
        </form>
      ) : null}
    </div>
  )
}
