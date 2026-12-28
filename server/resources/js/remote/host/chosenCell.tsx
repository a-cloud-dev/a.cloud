import type { ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import type { Mark } from '@a-cloud/ui/marks'
import { formatMoment } from '@a-cloud/ui/moment'
import { useT } from '@/i18n'
import { useStoredLocale } from '@/i18n/locale'
import { CellOpener } from '@/ui/CellOpener'
import { Menu } from '@/ui/Menu'
import { Text } from '@/ui/Text'
import { useSent } from './draft.ts'
import { ChoicePopup, DayPopup } from './lateParts.ts'
import { DateMark } from './dates.tsx'
import { Marks, MarkView, spokenIn } from './marks.tsx'
import { leadOf } from './optionLead.tsx'
import type { Session } from './session.ts'

type Cell = PropsOf<'Table'>['rows'][number]['cells'][number]
type ChosenCell = Extract<Cell, { value: string; marks?: Mark[] } | { day: string | null }>
export type Choices = PropsOf<'Table'>['columns'][number]['choices']
type Choice = NonNullable<Choices>[number]

const SEARCHED_FROM = 10
const FINGER_ROOM = 'relative px-1 pointer-coarse:after:absolute pointer-coarse:after:top-1/2 pointer-coarse:after:left-1/2 pointer-coarse:after:h-11 pointer-coarse:after:w-full pointer-coarse:after:min-w-11 pointer-coarse:after:-translate-1/2'
const SAYS_ITS_NAME = ['chip', 'tag', 'text']

export const isChosen = (cell: Cell | undefined): cell is ChosenCell => typeof cell === 'object' && !('kind' in cell) && ('value' in cell || 'day' in cell)

const valueOf = (cell: ChosenCell): string => ('day' in cell ? (cell.day ?? '') : cell.value)
const chosenFrom = (choices: Choices, value: string) => choices?.find((choice) => choice.value === value)

export const chosenWords = (cell: ChosenCell, choices: Choices): string => (cell.marks ? spokenIn(cell.marks) : 'day' in cell ? valueOf(cell) : (chosenFrom(cell.choices ?? choices, cell.value)?.label ?? ''))

function ChoiceFace({ session, choice }: { session: Session; choice: Choice }) {
  if (choice.mark && SAYS_ITS_NAME.includes(choice.mark.kind)) return <MarkView session={session} mark={choice.mark} links={false} truncate cell />
  return (
    <span className="inline-flex max-w-full min-w-0 items-center gap-2">
      {leadOf(session, choice)}
      <span className="truncate">{choice.label}</span>
    </span>
  )
}

type Props = { session: Session; cell: ChosenCell; choices: Choices; title: string; commit?: (text: string) => number; inRow?: boolean }

export function ChosenCellView({ session, cell, choices: shared, title, commit, inRow = false }: Props) {
  const t = useT()
  const locale = useStoredLocale()
  const [value, change] = useSent(session, valueOf(cell), (text: string) => commit?.(text) ?? null, 'choice')
  const isDay = 'day' in cell
  const choices = (isDay ? undefined : cell.choices) ?? shared ?? []
  const choice = isDay ? undefined : chosenFrom(choices, value)
  const isAsSent = value === valueOf(cell)
  const face: ReactNode =
    cell.marks && isAsSent ? (
      <Marks session={session} marks={cell.marks} links={false} truncate cell />
    ) : isDay && value !== '' ? (
      <DateMark value={value} size="normal" />
    ) : choice ? (
      <ChoiceFace session={session} choice={choice} />
    ) : (
      <Text tone="muted">{'\u2014'}</Text>
    )
  if (!commit) return face
  const words = isDay && !(cell.marks && isAsSent) ? value && formatMoment(value, 'date', locale) : isAsSent ? chosenWords(cell, choices) : choice?.label
  const label = t('plugin.table.change', { column: title, value: words || t('plugin.table.empty') })
  const choose = (next: string) => (next === value ? undefined : change(next))
  const trigger = <CellOpener aria-label={label} className={inRow ? FINGER_ROOM : undefined}>{face}</CellOpener>
  const listed = choices.map((each) => ({ value: each.value, text: each.label, label: <ChoiceFace session={session} choice={each} /> }))
  return (
    <span className={inRow ? 'flex min-w-0 grow' : '-mx-2 block'}>
      {isDay ? (
        <DayPopup label={title} trigger={trigger} value={value === '' ? null : value} onChoose={(day: string | null) => choose(day ?? '')} />
      ) : choices.length >= SEARCHED_FROM ? (
        <ChoicePopup label={title} trigger={trigger} value={value} choices={listed} onChoose={choose} />
      ) : (
        <Menu label={title} trigger={trigger} pullChooses={false} entries={listed.map((each) => ({ id: each.value, label: each.label, text: each.text, checked: each.value === value, onSelect: () => choose(each.value) }))} />
      )}
    </span>
  )
}
