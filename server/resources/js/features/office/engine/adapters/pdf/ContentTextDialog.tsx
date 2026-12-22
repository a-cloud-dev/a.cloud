import { useId, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { FilePenLineIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { PlainSelect, TextField } from '@/ui/Fields'
import { ToolbarButton } from '@/ui/kit'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import type { EngineSession } from '@/ui/editor/engine/session'
import type { AdapterContext } from '@/ui/editor/adapter'
import { runCommand } from '@/ui/editor/model/run'
import { canEditContentText, CONTENT_TEXT_PANEL, replacementOf, REPLACE_TEXT_LINE, type SourceLine, type SourceLines, validReplacement } from './contentText'

export function useTextEditAvailable({ session, readOnly, collab }: Pick<AdapterContext, 'session' | 'readOnly' | 'collab'>) {
  const commands = useSyncExternalStore(session.subscribe, session.commands)
  return canEditContentText(commands, readOnly, collab) && !session.trapped
}

const tools = new WeakMap<EngineSession, HTMLButtonElement>()

export function focusTextTool(session: EngineSession) {
  tools.get(session)?.focus({ preventScroll: true })
}

export function ContentTextTool(props: AdapterContext) {
  const t = useT()
  const phone = useIsPhone()
  const available = useTextEditAvailable(props)
  const active = props.panel === CONTENT_TEXT_PANEL
  return available ? (
    <ToolbarButton ref={(button) => { if (button) tools.set(props.session, button); else tools.delete(props.session) }} data-pdf-edit-text label={t('office.pdf.contentText.title')} text={phone ? undefined : t('office.pdf.contentText.title')}
      icon={FilePenLineIcon} pressed={active} disabled={props.session.view().pages.length === 0}
      onClick={() => props.setPanel?.(active ? null : CONTENT_TEXT_PANEL)}
      onKeyDown={(event) => { if (active && event.key === 'Escape') props.setPanel?.(null) }} />
  ) : null
}

type EditState = { id: number | undefined; phase: 'idle' | 'applying' | 'rejected'; draft: string }

export function useTextReplacement({ session, readOnly, collab }: Pick<AdapterContext, 'session' | 'readOnly' | 'collab'>, ticket: SourceLines, line: SourceLine | undefined, close: () => void) {
  const [draft, set] = useState<EditState | null>(null)
  const state: EditState = draft && draft.id === line?.line ? draft : { id: line?.line, phase: 'idle', draft: line?.text ?? '' }
  const applying = useRef(false)
  const { revision } = useSyncExternalStore(session.subscribe, session.state)
  const stale = revision !== ticket.revision
  const busy = state.phase === 'applying'
  const ready = Boolean(line && validReplacement(line.text, state.draft) && !busy && !stale)
  const apply = async () => {
    if (!line || !ready || applying.current ||
      !canEditContentText(session.commands(), readOnly, collab) || ticket.revision !== session.state().revision) return
    applying.current = true
    set({ ...state, phase: 'applying' })
    let accepted = false
    try {
      accepted = await runCommand(session, REPLACE_TEXT_LINE, replacementOf(ticket, line, state.draft))
    } catch {
      accepted = false
    } finally {
      applying.current = false
      if (accepted && session.state().revision > ticket.revision) close()
      else set({ ...state, phase: 'rejected' })
    }
  }
  return { ...state, stale, busy, ready, apply, setDraft: (draft: string) => set({ id: line?.line, phase: 'idle', draft }) }
}

type Replacement = ReturnType<typeof useTextReplacement>

function TextReplacementField({ replacement }: { replacement: Replacement }) {
  const t = useT()
  return (
    <>
      <TextField data-pdf-replacement label={t('office.pdf.contentText.replacement')} helper={t('office.pdf.contentText.rules')}
        value={replacement.draft} disabled={replacement.busy || replacement.stale} autoComplete="off" spellCheck={false}
        onChange={(event) => replacement.setDraft(event.target.value)} />
      {replacement.stale ? <Callout tone="warning">{t('office.pdf.contentText.stale')}</Callout> : null}
      {!replacement.stale && replacement.phase === 'rejected' ? <Callout tone="warning">{t('office.pdf.contentText.rejected')}</Callout> : null}
    </>
  )
}

export function TextReplacementActions({ replacement, cancel }: { replacement: Replacement; cancel: () => void }) {
  const t = useT()
  return (
    <>
      <Button compact disabled={replacement.busy} onClick={cancel}>{t('office.pdf.cancel')}</Button>
      <Button compact variant="filled" disabled={!replacement.ready} onClick={() => void replacement.apply()}>{t('office.pdf.contentText.apply')}</Button>
    </>
  )
}

export function NotRedaction() {
  const t = useT()
  return <p className="text-xs text-muted-foreground">{t('office.pdf.contentText.notRedaction')}</p>
}

function ListEditor({ context, ticket, line, close, picker, returnFocus }: {
  context: AdapterContext; ticket: SourceLines; line: SourceLine | undefined; close: () => void; picker: (busy: boolean) => ReactNode; returnFocus: () => void
}) {
  const t = useT()
  const replacement = useTextReplacement(context, ticket, line, close)
  return (
    <section aria-label={t('office.pdf.contentText.openList')} data-pdf-text-list
      className="shrink-0 border-b border-border bg-sidebar px-3 py-2"
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.stopPropagation()
          if (!replacement.busy) { close(); returnFocus() }
        }
        if (event.key === 'Enter' && event.target instanceof HTMLInputElement && !event.nativeEvent.isComposing) {
          event.preventDefault()
          void replacement.apply()
        }
      }}>
      <div className="grid gap-2 sm:grid-cols-2 sm:items-start">
        {picker(replacement.busy)}
        {line ? <TextReplacementField replacement={replacement} /> : null}
      </div>
      <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
        <NotRedaction />
        <div className="flex items-center gap-1">
          <TextReplacementActions replacement={replacement} cancel={() => { close(); returnFocus() }} />
        </div>
      </div>
    </section>

  )
}

export function ContentTextList({ context, ticket, close, restore }: { context: AdapterContext; ticket: SourceLines; close: () => void; restore: () => void }) {
  const t = useT()
  const id = useId()
  const [selected, choose] = useState('')
  const focusPicker = (element: HTMLSelectElement | null) => element?.focus({ preventScroll: true })
  const line = selected === '' ? undefined : ticket.lines.find((candidate) => candidate.line === Number(selected))
  return (
    <ListEditor context={context} ticket={ticket} line={line} close={close} returnFocus={restore}
      picker={(busy) => (
        <div className="grid min-w-0 gap-1">
          <label htmlFor={id} className="text-xs font-medium text-muted-foreground">{t('office.pdf.contentText.pick')}</label>
          <PlainSelect ref={focusPicker} id={id} className="w-full min-w-0" value={selected} disabled={busy} onChange={(event) => choose(event.target.value)}>
            <option value="">{t('office.pdf.contentText.choose')}</option>
            {ticket.lines.map((entry) => <option key={entry.line} value={entry.line}>{t('office.pdf.contentText.line', { n: entry.line + 1, text: entry.text })}</option>)}
          </PlainSelect>
        </div>
      )} />
  )
}
