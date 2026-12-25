import type { RibbonSmall } from '@a-cloud/ui/ribbon'
import { useT } from '@/i18n'
import { ChevronDownIcon } from 'lucide-react'
import { Icon } from '../Icon'
import { ToolbarButton } from '../kit/ToolbarButton'
import { Checkbox } from '../shadcn/checkbox'
import { cn } from '../shadcn/utils'
import { Drop } from './Drop'
import { Face } from './Face'
import { useRibbon, useValue } from './values'

type Of<K> = Extract<RibbonSmall, { kind: K }>

export function Press({ control }: { control: Of<'button'> | Of<'toggle'> }) {
  const { command } = useRibbon()
  const state = useValue(control.id)
  if (state.hidden) return null
  return <Face control={control} state={state} pressed={control.kind === 'toggle' ? state.pressed === true : undefined} onClick={() => command(control.id)} />
}

export function MenuFace({ control }: { control: Of<'menu'> }) {
  const state = useValue(control.id)
  if (state.hidden) return null
  return <Drop control={control} trigger={<Face control={control} state={state} menu />} />
}

export function Split({ control }: { control: Of<'split'> }) {
  const { command } = useRibbon()
  const t = useT()
  const state = useValue(control.id)
  if (state.hidden) return null
  const large = control.size === 'large'
  return (
    <span role="group" aria-label={control.label} className={cn('inline-flex', large ? 'h-full flex-col' : 'items-center')}>
      <Face control={control} state={state} pressed={state.pressed} className={large ? 'h-auto rounded-b-none pb-0' : 'rounded-r-none'} onClick={() => command(control.id)} />
      <Drop
        control={control}
        trigger={
          <ToolbarButton data-ribbon-item label={t('ribbon.options', { label: state.label ?? control.label })} aria-haspopup="menu" disabled={state.disabled} icon={<Icon icon={ChevronDownIcon} size={12} />} className={large ? 'h-auto w-full flex-1 items-start rounded-t-none' : 'h-7 min-w-4 rounded-l-none'} />
        }
      />
    </span>
  )
}

export function Check({ control }: { control: Of<'check'> }) {
  const { command } = useRibbon()
  const state = useValue(control.id)
  if (state.hidden) return null
  return (
    <label className="flex h-7 items-center gap-2 px-1.5 text-sm whitespace-nowrap">
      <Checkbox data-ribbon-item data-tip={control.tip ?? control.label} checked={state.mixed ? 'indeterminate' : state.pressed === true} disabled={state.disabled} onCheckedChange={() => command(control.id)} />
      {state.label ?? control.label}
    </label>
  )
}
