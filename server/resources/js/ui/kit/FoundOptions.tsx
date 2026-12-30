import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { PlusIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { vertical } from '../keys'
import { Icon } from '../Icon'
import { InlineInput } from './InlineInput'
import { Option } from './Option'

type Found = { id: string; label: string; lead?: ReactNode }
type Props = { label: string; options: readonly Found[]; value: readonly string[]; some?: readonly string[]; onToggle: (id: string) => void; onCreate?: (name: string) => void }

const LONGEST = 200
const plain = (text: string) => text.trim().toLocaleLowerCase()

export function FoundOptions({ label, options, value, some = [], onToggle, onCreate }: Props) {
  const t = useT()
  const list = useId()
  const asked = t(onCreate ? 'choice.find' : 'choice.look')
  const [text, setText] = useState('')
  const [index, setIndex] = useState(0)
  const name = text.trim()
  const found = options.filter((option) => plain(option.label).includes(plain(text)))
  const isNew = onCreate !== undefined && name !== '' && !options.some((option) => plain(option.label) === plain(text))
  const last = found.length - (isNew ? 0 : 1)
  const at = Math.min(index, Math.max(last, 0))
  const box = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => void box.current?.children[at]?.scrollIntoView({ block: 'nearest' }), [at])
  const look = (next: string) => {
    setText(next)
    setIndex(0)
  }
  const pick = (place: number) => {
    const option = found[place]
    if (option) onToggle(option.id)
    else if (isNew) onCreate?.(name)
    else return
    if (name !== '') look('')
  }
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return
    const step = vertical(event.key)
    if (step === 0 && event.key !== 'Enter') return
    event.preventDefault()
    if (step === 0) pick(at)
    else setIndex(Math.min(Math.max(at + step, 0), Math.max(last, 0)))
  }
  return (
    <>
      <div className="p-1">
        <InlineInput
          label={asked}
          placeholder={asked}
          width="100%"
          autoFocus
          value={text}
          onChange={(event) => look(event.target.value)}
          onKeyDown={onKeyDown}
          inputProps={{ role: 'combobox', maxLength: LONGEST, 'aria-expanded': true, 'aria-autocomplete': 'list', 'aria-controls': list, 'aria-activedescendant': last < 0 ? undefined : `${list}-${at}` }}
        />
      </div>
      <div ref={box} id={list} role="listbox" aria-multiselectable aria-label={label} className="scroll-thin max-h-72 overflow-y-auto p-1 pt-0 empty:hidden">
        {found.map((option, place) => (
          <Option key={option.id} id={`${list}-${place}`} checkable reached={false} selected={value.includes(option.id)} mixed={some.includes(option.id)} active={place === at} onHover={() => setIndex(place)} onPick={() => pick(place)}>
            {option.lead}
            {option.label}
          </Option>
        ))}
        {isNew ? (
          <Option id={`${list}-${found.length}`} selected={false} active={found.length === at} onHover={() => setIndex(found.length)} onPick={() => pick(found.length)}>
            <Icon icon={PlusIcon} size={16} />
            {t('choice.create', { name })}
          </Option>
        ) : null}
      </div>
    </>
  )
}
