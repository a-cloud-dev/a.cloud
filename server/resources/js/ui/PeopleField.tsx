import { useId, useRef, useState, type FocusEvent, type MouseEvent } from 'react'
import { Avatar } from './Avatar'
import { InputSuggestions } from './kit/InputSuggestions'
import { Chips, type ChipTexts } from './peopleField/Chips'
import type { PersonEntry } from './peopleField/entries'
import { usePeople, type PeopleState } from './peopleField/usePeople'
import { lineClass, lineLabelClass } from './lineField'
import { cn } from './shadcn/utils'

export type { PersonEntry }

export type PeopleFieldProps = Omit<PeopleState, 'announce'> & {
  label: string
  placeholder?: string
  hint?: string
  error?: string
  disabled?: boolean
  autoFocus?: boolean
  line?: boolean
  picture?: (person: PersonEntry) => string | undefined
  texts: ChipTexts & PeopleState['announce'] & { suggestions: string }
}

const BOX = 'flex min-h-control w-full min-w-0 flex-wrap items-center gap-1 rounded-md border border-input bg-background px-1 py-0.5 text-base text-foreground focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/25 has-[input:disabled]:bg-muted has-[input:disabled]:text-muted-foreground'

function Suggestion({ person, picture }: { person: PersonEntry; picture: PeopleFieldProps['picture'] }) {
  return (
    <span className="flex min-w-0 items-center gap-2 py-1">
      <Avatar name={person.title} size={24} src={picture?.(person)} />
      <span className="grid min-w-0">
        <span className="truncate">{person.title}</span>
        {person.description ? <span className="truncate text-xs text-muted-foreground">{person.description}</span> : null}
      </span>
    </span>
  )
}

export function PeopleField(props: PeopleFieldProps) {
  const { label, value, placeholder, hint, error, disabled = false, autoFocus, line = false, picture, texts } = props
  const id = useId()
  const listId = `${id}-list`
  const note = `${id}-note`
  const input = useRef<HTMLInputElement>(null)
  const chips = useRef<(HTMLElement | null)[]>([])
  const [anchor, setAnchor] = useState<HTMLDivElement | null>(null)
  const people = usePeople({ ...props, announce: texts }, { input, chips })
  const { shown, active } = people.suggestions
  const open = shown.length > 0
  const message = error ?? hint
  const leave = (event: FocusEvent) => {
    if (event.currentTarget.contains(event.relatedTarget)) return
    people.commit()
    people.suggestions.close()
  }
  const press = (event: MouseEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget) return
    event.preventDefault()
    input.current?.focus()
  }
  return (
    <div data-slot="people-field" data-line={line || undefined} onBlur={leave} className={cn('w-full min-w-0', line ? lineClass : 'flex flex-col gap-1', line && error && 'border-destructive')}>
      <label htmlFor={id} className={line ? lineLabelClass : 'text-xs font-medium text-muted-foreground'}>
        {label}
      </label>
      <div ref={setAnchor} onMouseDown={press} className={line ? 'flex min-h-10 min-w-0 flex-1 flex-wrap items-center gap-1 py-0.5 text-base' : cn(BOX, error && 'border-destructive')}>
        <Chips people={value} nodesRef={chips} disabled={disabled} texts={texts} picture={picture} onRemove={people.remove} onEdit={people.edit} focusChip={people.focusChip} />
        <input
          ref={input}
          id={id}
          value={people.text}
          disabled={disabled}
          autoFocus={autoFocus}
          placeholder={value.length === 0 ? placeholder : undefined}
          onChange={(event) => people.change(event.target.value)}
          onKeyDown={people.keyDown}
          onPaste={people.paste}
          role="combobox"
          aria-expanded={open}
          aria-autocomplete="list"
          aria-controls={open ? listId : undefined}
          aria-activedescendant={open ? `${listId}-${active}` : undefined}
          aria-invalid={error || value.some((person) => person.invalid) ? true : undefined}
          aria-describedby={message ? note : undefined}
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          className={cn('h-6 min-w-16 flex-1 bg-transparent outline-none placeholder:text-subtle pointer-coarse:h-8', (!line || value.length > 0) && 'px-2')}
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
        label={texts.suggestions}
        id={listId}
        active={active}
        onPick={(index) => people.commit(shown[index])}
        options={shown.map((person) => ({ id: person.id, label: <Suggestion person={person} picture={picture} /> }))}
      />
    </div>
  )
}
