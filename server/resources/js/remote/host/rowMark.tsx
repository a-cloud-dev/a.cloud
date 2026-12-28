import { createContext, use, type DragEvent, type ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { cn } from '@/ui/cn'
import { ChosenCellView, isChosen } from './chosenCell.tsx'
import type { Session } from './session.ts'
import { TypedCell } from './typedCell.tsx'

type Trailing = NonNullable<PropsOf<'ListItem'>['trailing']>[number]
export type ChosenMark = Exclude<Trailing, { kind: string }>
type Editing = { choices: PropsOf<'List'>['choices']; edit?: (item: string, key: string, text: string) => number }

export const RowEditing = createContext<Editing>({ choices: undefined })

const SHORT = 6

const stay = (event: DragEvent) => {
  event.preventDefault()
  event.stopPropagation()
}

type Props = { session: Session; mark: ChosenMark; item?: string; name: string; readOnly?: boolean }

export function RowMark({ session, mark, item, name, readOnly = false }: Props): ReactNode {
  const { choices, edit } = use(RowEditing)
  const { key } = mark
  const shared = choices?.find((each) => each.key === key)
  const title = shared?.title ?? key
  const commit = edit && item !== undefined && !readOnly ? (text: string) => edit(item, key, text) : undefined
  const isTyped = !isChosen(mark)
  if (!commit) return isTyped ? mark.text : <ChosenCellView session={session} cell={mark} choices={shared?.choices} title={title} />
  return (
    <span data-row-mark={key} draggable onDragStart={stay} className={cn('inline-flex min-w-0 items-center text-sm has-data-[slot=status-chip]:shrink-0 has-data-[slot=tag]:shrink-0', isTyped && 'shrink-0')}>
      {isTyped ? (
        <span className={mark.text.length > SHORT ? 'w-32' : 'w-14'}>
          <TypedCell session={session} text={mark.text} label={`${title}, ${name}`} end commit={commit} />
        </span>
      ) : (
        <ChosenCellView session={session} cell={mark} choices={shared?.choices} title={title} commit={commit} inRow />
      )}
    </span>
  )
}
