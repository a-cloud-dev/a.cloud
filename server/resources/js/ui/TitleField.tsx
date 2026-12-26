import { useRef, type KeyboardEvent } from 'react'
import { useT } from '@/i18n'
import { AutoTextarea } from './AutoTextarea'
import { Button } from './Button'
import { focusNextEditable } from './dom/focusNext'
import { useOwnText } from './hooks/useOwnText'
import { useBarPart } from './appBar'
import { usePassed } from './hooks/usePassed'
import { PageHeading } from './PageHeading'

type Props = {
  label: string
  value: string
  placeholder?: string
  readOnly?: boolean
  autoFocus?: boolean
  onChange?: (value: string) => void
  onCommit?: (value: string) => void
  mark?: string
  onMark?: () => void
  level?: 'h1' | 'h2'
}

export function PageTitleField(props: Omit<Props, 'level'>) {
  const ref = useRef<HTMLDivElement>(null)
  useBarPart('passed', usePassed(ref) ? props.value : null)
  return (
    <div ref={ref} data-slot="page-title">
      {props.readOnly ? null : <PageHeading title={props.value} />}
      <TitleField {...props} level="h1" />
    </div>
  )
}

const FACE = 'block w-full min-w-0 px-0 py-1 text-2xl font-semibold tracking-tight break-words text-foreground'
export function TitleField({ mark, onMark, ...props }: Props) {
  const t = useT()
  if (mark === undefined || mark === '') return <Field {...props} />
  return (
    <div className="flex min-w-0 items-start gap-2">
      {onMark ? (
        <Button variant="quiet" aria-label={t('plugin.title.mark')} className="h-10 shrink-0 px-1.5 text-2xl" onClick={onMark}>
          {mark}
        </Button>
      ) : (
        <span className="shrink-0 py-1 text-2xl">{mark}</span>
      )}
      <Field {...props} />
    </div>
  )
}

function Field({ label, value, placeholder, readOnly = false, autoFocus, onChange, onCommit, level: Level = 'h2' }: Omit<Props, 'mark' | 'onMark'>) {
  const kept = useOwnText(value)
  if (readOnly) {
    return (
      <Level data-slot="title-field" className={`m-0 min-h-10 ${FACE}`}>
        {value}
      </Level>
    )
  }
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key !== 'Enter' || event.nativeEvent.isComposing) return
    if (event.metaKey || event.ctrlKey) {
      event.currentTarget.blur()
      return
    }
    event.preventDefault()
    focusNextEditable(event.currentTarget)
  }
  return (
    <AutoTextarea
      key={onChange ? undefined : kept.round}
      aria-label={label}
      placeholder={placeholder ?? label}
      autoFocus={autoFocus}
      defaultValue={onChange ? undefined : kept.text}
      value={onChange ? value : undefined}
      onChange={onChange ? (event) => onChange(event.target.value.replaceAll('\n', ' ')) : (event) => kept.write(event.target.value)}
      onFocus={(event) => kept.enter(event.target.value)}
      onBlur={(event) => {
        const next = event.target.value.replaceAll('\n', ' ')
        const isCommitted = onChange !== undefined || next !== kept.start
        kept.leave(event.target.value, isCommitted)
        if (isCommitted) onCommit?.(next)
      }}
      onKeyDown={onKeyDown}
      className={`max-h-none ${FACE}`}
    />
  )
}
