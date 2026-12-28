import type { KeyboardEvent, RefObject } from 'react'
import { useT } from '@/i18n'
import { TriangleAlertIcon, XIcon } from 'lucide-react'
import { Avatar } from '../Avatar'
import { cn } from '../shadcn/utils'
import { CHIP } from '../kit/chip'
import type { PersonEntry } from './entries'

type Props = {
  people: readonly PersonEntry[]
  nodesRef: RefObject<(HTMLElement | null)[]>
  disabled: boolean
  label: string
  picture?: (person: PersonEntry) => string | undefined
  onRemove: (at: number) => void
  onEdit: (at: number) => void
  onPress?: () => void
  focusChip: (at: number) => void
}

const spoken = (person: PersonEntry) => (person.description && person.description !== person.title ? `${person.title}, ${person.description}` : person.title)

function chipKeys(at: number, { onRemove, onEdit, focusChip }: Props) {
  return (event: KeyboardEvent) => {
    const actions: Partial<Record<string, () => void>> = {
      ArrowLeft: () => focusChip(Math.max(0, at - 1)),
      ArrowRight: () => focusChip(at + 1),
      Escape: () => focusChip(Number.MAX_SAFE_INTEGER),
      Backspace: () => {
        focusChip(at > 0 ? at - 1 : at + 1)
        onRemove(at)
      },
      Delete: () => {
        focusChip(at + 1)
        onRemove(at)
      },
      Enter: () => onEdit(at),
      F2: () => onEdit(at),
    }
    const run = actions[event.key]
    if (!run || event.metaKey || event.ctrlKey || event.altKey) return
    event.preventDefault()
    event.stopPropagation()
    run()
  }
}

function Chip({ at, person, ...props }: Props & { at: number; person: PersonEntry }) {
  const t = useT()
  const { disabled, picture, onRemove, onEdit, onPress, nodesRef } = props
  const name = person.invalid ? t('plugin.people.invalid', { name: spoken(person) }) : spoken(person)
  return (
    <li className={cn(CHIP, 'h-6 min-w-0 max-w-full gap-1 border border-transparent bg-muted pl-0.5 text-foreground focus-within:border-ring focus-within:bg-selected pointer-coarse:h-8', person.invalid && 'border-destructive text-destructive')}>
      <button
        type="button"
        tabIndex={-1}
        data-chip
        ref={(node) => {
          nodesRef.current[at] = node
        }}
        aria-label={name}
        title={spoken(person)}
        disabled={disabled}
        onDoubleClick={() => onEdit(at)}
        onKeyDown={chipKeys(at, props)}
        onClick={onPress ?? ((event) => event.currentTarget.focus())}
        className="flex h-full min-w-0 items-center gap-1 rounded-sm px-0.5 outline-none"
      >
        {person.invalid ? <TriangleAlertIcon className="size-3.5 shrink-0" aria-hidden /> : <Avatar name={person.title} size={16} src={picture?.(person)} />}
        <span className="truncate">{person.title}</span>
      </button>
      {disabled ? (
        <span className="w-1" />
      ) : (
        <button type="button" tabIndex={-1} aria-label={t('plugin.people.remove', { name: person.title })} onClick={() => onRemove(at)} className="inline-flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted-foreground outline-none hover:bg-accent hover:text-foreground pointer-coarse:size-8">
          <XIcon className="size-3" aria-hidden />
        </button>
      )}
    </li>
  )
}

export function Chips(props: Props) {
  const t = useT()
  if (props.people.length === 0) return null
  return (
    <ul aria-label={t('plugin.people.chosen', { label: props.label })} className="contents">
      {props.people.map((person, at) => (
        <Chip key={person.id} {...props} at={at} person={person} />
      ))}
    </ul>
  )
}
