import { useState, type KeyboardEvent, type RefCallback } from 'react'
import { PlainInput, PlainSelect, PlainTextarea } from '@/ui/Fields'
import type { EngineSession } from '@/ui/editor/engine/session'
import { runCommand } from '@/ui/editor/model/run'
import type { NamedWidget } from './formWidgets'
import type { PdfField } from './types'

type Control = HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement
type ControlProps = { field: PdfField; session: EngineSession; locked: boolean; attach: RefCallback<Control> }
type Props = {
  widgets: readonly NamedWidget[]
  page: number
  css: number
  session: EngineSession
  readOnly: boolean
  target: string | null
  scope: string
  move: (entry: NamedWidget, direction: 1 | -1) => boolean
  setFocusedPage: (page: number | null) => void
}

const FRAME = 'h-full w-full rounded-sm border-signal-blue bg-background px-1 py-0 text-sm disabled:bg-muted disabled:text-muted-foreground disabled:opacity-100'
const TOGGLE = 'm-0 size-full cursor-pointer appearance-auto p-0 accent-primary disabled:cursor-default'

function fill(session: EngineSession, name: string, value: string | boolean | string[]): void {
  runCommand(session, 'form.fill', { name, value })
}

function TextWidget({ field, session, locked, attach }: ControlProps) {
  const [draft, setDraft] = useState<string | null>(null)
  const base = field.value[0] ?? ''
  const props = {
    'aria-label': field.tooltip || field.name,
    value: draft ?? base,
    disabled: locked,
    maxLength: field.maxLen ?? undefined,
    ref: attach,
    onBlur: () => {
      if (!locked && draft !== null && draft !== base) fill(session, field.name, draft)
      setDraft(null)
    },
  }
  return field.multiline ? (
    <PlainTextarea {...props} className={`${FRAME} min-h-0 resize-none`} onChange={(event) => setDraft(event.target.value)} />
  ) : (
    <PlainInput {...props} className={FRAME} onChange={(event) => setDraft(event.target.value)} onKeyDown={(event) => {
      if (event.key === 'Enter' && !event.nativeEvent.isComposing) event.currentTarget.blur()
    }} />
  )
}

function ChoiceWidget({ field, session, locked, attach }: ControlProps) {
  const selected = field.value[0] ?? ''
  return (
    <PlainSelect ref={attach} aria-label={field.tooltip || field.name} value={selected} disabled={locked} className={FRAME}
      onChange={(event) => !locked && fill(session, field.name, [event.target.value])}>
      <option value="" />
      {selected && !field.options.some(([value]) => value === selected) ? <option value={selected}>{selected}</option> : null}
      {field.options.filter(([value]) => value !== '').map(([value, shown], index) => <option key={`${index}:${value}`} value={value}>{shown}</option>)}
    </PlainSelect>
  )
}

function WidgetControl({ entry, session, locked, attach, scope }: {
  entry: NamedWidget
  session: EngineSession
  locked: boolean
  attach: RefCallback<Control>
  scope: string
}) {
  const { field, widget } = entry
  const label = field.tooltip || field.name
  if (field.kind === 'text') return <TextWidget field={field} session={session} locked={locked} attach={attach} />
  if (field.kind === 'combo' || field.kind === 'list') return <ChoiceWidget field={field} session={session} locked={locked} attach={attach} />
  if (field.kind === 'checkbox') {
    const checked = field.value.length > 0 && field.value[0] !== 'Off'
    return <PlainInput ref={attach} type="checkbox" aria-label={label} checked={checked} disabled={locked} className={TOGGLE}
      onChange={(event) => !locked && fill(session, field.name, event.target.checked)} />
  }
  if (field.kind === 'radio' && widget.on) {
    const value = widget.on
    return <PlainInput ref={attach} type="radio" name={`${scope}:${field.name}`} aria-label={`${label}: ${value}`} checked={field.value[0] === value}
      disabled={locked} className={TOGGLE} onChange={() => !locked && fill(session, field.name, value)} />
  }
  return null
}

function controlTab(event: KeyboardEvent, entry: NamedWidget, move: Props['move']): void {
  if (event.key !== 'Tab' || event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return
  if (move(entry, event.shiftKey ? -1 : 1)) event.preventDefault()
}

export function FieldLayer({ widgets, page, css, session, readOnly, target, scope, move, setFocusedPage }: Props) {
  return (
    <>
      {widgets.map((entry) => {
        const { key, field, widget } = entry
        const locked = readOnly || field.readOnly
        const attach: RefCallback<Control> = target === key && !locked ? (control) => {
          if (!control) return
          control.focus()
          control.scrollIntoView({ block: 'nearest', inline: 'nearest' })
        } : () => {}
        return (
          <div key={key} data-pdf-control data-field={field.name} data-testid="pdf-field" className="absolute bg-background"
            style={{ left: widget.x * css, top: widget.y * css, width: widget.w * css, height: widget.h * css }}
            onFocus={() => setFocusedPage(page)}
            onBlur={() => setFocusedPage(null)}
            onKeyDown={(event) => !locked && controlTab(event, entry, move)}>
            <WidgetControl entry={entry} session={session} locked={locked} attach={attach} scope={scope} />
          </div>
        )
      })}
    </>
  )
}
