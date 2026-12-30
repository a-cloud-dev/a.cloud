import { useId, useRef, useState, type FocusEvent, type MouseEvent } from 'react'
import { useT } from '@/i18n'
import { Avatar } from './Avatar'
import { InputSuggestions } from './kit/InputSuggestions'
import { Chips } from './peopleField/Chips'
import type { PersonEntry } from './peopleField/entries'
import { usePeople, type PeopleState } from './peopleField/usePeople'
import { lineClass, lineLabelClass } from './lineField'
import { cn } from './shadcn/utils'

export type { PersonEntry }

type PeopleFieldProps = PeopleState & {
  label: string
  placeholder?: string
  hint?: string
  error?: string
  disabled?: boolean
  autoFocus?: boolean
  line?: boolean
  plain?: boolean
  picture?: (person: PersonEntry) => string | undefined
}

const BOX = 'flex min-h-control w-full min-w-0 flex-wrap items-center gap-1 rounded-md border border-input bg-background px-1 py-0.5 text-base text-foreground focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/25 has-[input:disabled]:bg-muted has-[input:disabled]:text-muted-foreground'
const PLAIN = 'border-transparent bg-transparent hover:bg-accent focus-within:bg-background focus-within:hover:bg-background in-data-[slot=property-value]:-ml-2.75'

function Suggestion({ person, picture }: { person: PersonEntry; picture: PeopleFieldProps['picture'] }) {
  const isBlocked = person.blocked !== undefined
  return (
    <span className="flex min-w-0 items-center gap-2 py-1">
      <span className={cn('inline-flex shrink-0', isBlocked && 'opacity-50')}>
        <Avatar name={person.title} size={24} src={picture?.(person)} />
      </span>
      <span className={cn('grid min-w-0', isBlocked && 'text-muted-foreground')}>
        <span className="truncate">{person.title}</span>
        {person.description ? <span className="truncate text-xs text-muted-foreground">{person.description}</span> : null}
        {isBlocked ? <span className="text-xs whitespace-normal">{person.blocked}</span> : null}
      </span>
    </span>
  )
}

export function PeopleField(props: PeopleFieldProps) {
  const { label, value, placeholder, hint, error, disabled = false, autoFocus, line = false, plain = false, most, picture } = props
  const t = useT()
  const id = useId()
  const listId = `${id}-list`
  const note = `${id}-note`
  const input = useRef<HTMLInputElement>(null)
  const chips = useRef<(HTMLElement | null)[]>([])
  const [anchor, setAnchor] = useState<HTMLDivElement | null>(null)
  const people = usePeople(props, { input, chips })
  const { shown, active } = people.suggestions
  const isOne = most === 1
  const isHeld = isOne && value.length > 0
  const open = shown.length > 0
  const message = error ?? hint
  const leave = (event: FocusEvent) => {
    if (!event.currentTarget.contains(event.relatedTarget)) people.leave()
  }
  const press = (event: MouseEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget) return
    event.preventDefault()
    people.begin()
  }
  return (
    <div data-slot="people-field" data-line={line || undefined} onBlur={leave} className={cn('w-full min-w-0', line ? lineClass : 'flex flex-col gap-1', line && error && 'border-destructive')}>
      <label htmlFor={id} className={plain ? 'sr-only' : line ? lineLabelClass : 'text-xs font-medium text-muted-foreground'}>
        {label}
      </label>
      <div ref={setAnchor} onMouseDown={press} className={cn(line ? 'flex min-h-10 min-w-0 flex-1 flex-wrap items-center gap-1 py-0.5 text-base' : cn(BOX, plain && PLAIN, error && 'border-destructive'), isHeld && 'flex-nowrap')}>
        <Chips people={value} nodesRef={chips} disabled={disabled} label={label} picture={picture} onRemove={people.remove} onEdit={people.edit} onPress={isOne ? people.begin : undefined} focusChip={people.focusChip} />
        <input
          ref={input}
          id={id}
          value={people.text}
          disabled={disabled}
          autoFocus={autoFocus}
          placeholder={value.length === 0 ? placeholder : undefined}
          onChange={(event) => people.change(event.target.value)}
          onClick={people.offer}
          onKeyDown={people.keyDown}
          onPaste={people.paste}
          role="combobox"
          aria-expanded={open}
          aria-autocomplete="list"
          aria-controls={open ? listId : undefined}
          aria-activedescendant={open && active >= 0 ? `${listId}-${active}` : undefined}
          aria-invalid={error || value.some((person) => person.invalid) ? true : undefined}
          aria-describedby={message ? note : undefined}
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          className={cn('h-6 flex-1 bg-transparent outline-none placeholder:text-subtle pointer-coarse:h-8', isHeld ? cn('min-w-0 focus:min-w-12', people.text !== '' && 'focus:min-w-1/2') : 'min-w-16', (!line || value.length > 0) && 'px-2')}
        />
      </div>
      {message ? (
        <p id={note} role={error ? 'alert' : undefined} className={cn('text-xs', line && 'basis-full pb-2', error ? 'text-destructive' : 'text-muted-foreground')}>
          {message}
        </p>
      ) : null}
      <span aria-live="polite" className="sr-only">
        {people.said}
      </span>
      <InputSuggestions
        anchor={open ? anchor : null}
        label={t('plugin.people.suggestions')}
        id={listId}
        active={active}
        onPick={(index) => people.commit(shown[index])}
        options={shown.map((person) => ({ id: person.id, disabled: person.blocked !== undefined, label: <Suggestion person={person} picture={picture} /> }))}
      />
    </div>
  )
}
