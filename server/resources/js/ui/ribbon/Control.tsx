import { memo } from 'react'
import { cn } from '../shadcn/utils'
import type { RibbonControl, RibbonSmall } from '@a-cloud/ui/ribbon'
import { Hue } from './Hue'
import { Count, Pick } from './Pick'
import { Check, MenuFace, Press, Split } from './Press'
import { Tiles } from './Tiles'

export const SmallControl = memo(function SmallControl({ control }: { control: RibbonSmall }) {
  switch (control.kind) {
    case 'button':
    case 'toggle':
      return <Press control={control} />
    case 'menu':
      return <MenuFace control={control} />
    case 'split':
      return <Split control={control} />
    case 'check':
      return <Check control={control} />
    case 'select':
      return <Pick control={control} />
    case 'colour':
      return <Hue control={control} />
    case 'stepper':
      return <Count control={control} />
    case 'gap':
      return <span aria-hidden className="w-2" />
  }
})

const FIELDS: ReadonlyArray<RibbonControl['kind']> = ['select', 'stepper', 'check']

export const Control = memo(function Control({ control, tiles = 5, flat }: { control: RibbonControl; tiles?: number; flat?: boolean }) {
  if (control.kind === 'gallery') return <Tiles control={control} visible={Math.min(control.visible ?? 5, tiles)} />
  if (control.kind !== 'rows') {
    if (!FIELDS.includes(control.kind)) return <SmallControl control={control} />
    return (
      <div className="flex h-7 items-center gap-1 px-2">
        <SmallControl control={control} />
      </div>
    )
  }
  const line = flat && control.rows.every((row) => row.length === 1)
  return (
    <div className={cn('flex justify-start gap-0.5', line ? 'items-center' : 'flex-col')}>
      {control.rows.map((row, index) => (
        <div key={index} className="flex items-center gap-px">
          {row.map((small, at) => (
            <SmallControl key={'id' in small ? small.id : at} control={small} />
          ))}
        </div>
      ))}
    </div>
  )
})
