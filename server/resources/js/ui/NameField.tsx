import { useId, useRef, useState, type KeyboardEvent, type ReactElement } from 'react'
import { useT } from '@/i18n'
import { CheckIcon, XIcon } from 'lucide-react'
import { IconButton } from './Button'
import { useOutsideClick } from './hooks/useOutsideClick'
import { glyph, type LucideIcon } from './Icon'
import { inputClass } from './shadcn/input'
import { cn } from './shadcn/utils'

type Problem = string | null | undefined | void

type Props = {
  label: string
  initial?: string
  placeholder?: string
  icon?: LucideIcon | ReactElement
  selectTo?: number
  creates?: boolean
  problem?: string
  waiting?: boolean
  saveLabel?: string
  onSave: (name: string) => Problem | Promise<Problem>
  onCancel: () => void
}

type State = { typed: string | null; error: string | null; busy: boolean }

export function NameField({ label, initial = '', placeholder, icon, selectTo, creates = false, problem, waiting = false, saveLabel, onSave, onCancel }: Props) {
  const t = useT()
  const [state, setState] = useState<State>({ typed: null, error: null, busy: false })
  const box = useRef<HTMLDivElement>(null)
  const sending = useRef(false)
  const note = useId()
  const value = state.typed ?? initial
  const name = value.trim()
  const shown = state.error ?? problem
  const save = async () => {
    if (sending.current || waiting) return
    if (name === '' || (!creates && name === initial)) return onCancel()
    sending.current = true
    setState({ ...state, busy: true })
    const refused = await onSave(name)
    sending.current = false
    setState((current) => ({ ...current, busy: false, error: refused ?? null }))
  }
  useOutsideClick(box, () => (name === '' || name === initial ? onCancel() : void save()), !state.busy && !waiting && !shown)
  const onKeyDown = (event: KeyboardEvent) => {
    event.stopPropagation()
    if (event.key === 'Escape') {
      event.preventDefault()
      onCancel()
    }
    if (event.key === 'Enter' && event.target instanceof HTMLInputElement && !event.nativeEvent.isComposing) {
      event.preventDefault()
      void save()
    }
  }
  return (
    <div
      ref={box}
      data-slot="name-field"
      role="presentation"
      onClick={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      onPointerDown={(event) => event.stopPropagation()}
      onKeyDown={onKeyDown}
      className="relative flex min-w-0 flex-1 items-center gap-1"
    >
      {icon ? <span className="mx-1 inline-flex shrink-0 text-muted-foreground">{glyph(icon, 16)}</span> : null}
      <input
        autoFocus
        autoComplete="off"
        aria-label={label}
        aria-invalid={shown ? true : undefined}
        aria-describedby={shown ? note : undefined}
        placeholder={placeholder}
        value={value}
        onFocus={(event) => event.currentTarget.setSelectionRange(0, selectTo ?? event.currentTarget.value.length)}
        onChange={(event) => setState({ ...state, typed: event.target.value, error: null })}
        className={cn(inputClass, 'h-dense flex-1 px-2 text-sm')}
      />
      <IconButton small icon={CheckIcon} label={saveLabel ?? t('common.save')} disabled={state.busy || waiting || name === ''} onClick={() => void save()} />
      <IconButton small icon={XIcon} label={t('common.cancel')} onClick={onCancel} />
      {shown ? (
        <p id={note} role="alert" className="absolute top-full left-0 z-20 mt-1 rounded-md border border-destructive bg-popover px-2 py-1 text-xs text-destructive shadow-md">
          {shown}
        </p>
      ) : null}
    </div>
  )
}
