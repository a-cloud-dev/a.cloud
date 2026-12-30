import type { ReactNode } from 'react'
import { Popover } from '../Popover'
import { Option } from './Option'

type InputSuggestion = { id: string; label: ReactNode; disabled?: boolean }

type Props = {
  anchor: HTMLElement | null
  label: string
  options: readonly InputSuggestion[]
  active: number
  onPick: (index: number) => void
  id: string
  asWide?: boolean
}

export function InputSuggestions({ anchor, label, options, active, onPick, id, asWide = false }: Props) {
  return (
    <Popover focus="keep" target={anchor} open={options.length > 0} id={id} role="listbox" label={label} size={asWide ? 'match' : 'menu'} padding="list">
      {options.map((option, index) => (
        <Option key={option.id} id={`${id}-${index}`} selected={index === active} active={index === active} disabled={option.disabled} onPick={() => onPick(index)}>
          {option.label}
        </Option>
      ))}
    </Popover>
  )
}
