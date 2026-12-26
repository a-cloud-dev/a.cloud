import type { KeyboardEvent, Ref } from 'react'
import { useT } from '@/i18n'
import { useDebouncedCallback } from '@/ui/hooks/useDebouncedCallback'
import { focusFirst } from '@/ui/hooks/useHotkeys'
import { SearchField } from '@/ui/kit'

const SETTLED_MS = 180

type Props = { ref: Ref<HTMLInputElement>; initial: string; onChange: (name: string) => void }

export function NameFilter({ ref, initial, onChange }: Props) {
  const label = useT()('files.filter.name')
  const send = useDebouncedCallback((typed: string) => onChange(typed.trim()), SETTLED_MS)
  const toTheList = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key !== 'ArrowDown' && event.key !== 'Escape') return
    event.preventDefault()
    if (event.key === 'Escape' && event.currentTarget.value !== '') {
      event.currentTarget.value = ''
      send('')
    }
    focusFirst('[role="grid"]')
  }
  return (
    <div className="hidden w-52 sm:block">
      <SearchField inputRef={ref} label={label} placeholder={label} defaultValue={initial} onChange={send} onSubmit={() => focusFirst('[role="grid"]')} onKeyDown={toTheList} />
    </div>
  )
}
