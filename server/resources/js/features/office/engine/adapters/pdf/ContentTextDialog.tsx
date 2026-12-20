import { useId, useRef, useState, useSyncExternalStore } from 'react'
import { FilePenLineIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog } from '@/ui/Dialog'
import { PlainSelect, TextField } from '@/ui/Fields'
import { ToolbarButton } from '@/ui/kit'
import type { AdapterContext } from '@/ui/editor/adapter'
import { runCommand } from '@/ui/editor/model/run'
import { canEditContentText, LIST_TEXT_LINES, parseSourceLines, replacementOf, REPLACE_TEXT_LINE, type SourceLines, validReplacement } from './contentText'
import { useCurrentPage } from './usePdfView'

type Lookup =
  | { status: 'loading' | 'unavailable' | 'stale'; page: number }
  | { status: 'ready'; page: number; ticket: SourceLines; selected: number | null; draft: string; phase: 'idle' | 'applying' | 'rejected' }

export function ContentTextTool({ session, readOnly, collab }: AdapterContext) {
  const t = useT()
  const trigger = useRef<HTMLButtonElement>(null)
  const commands = useSyncExternalStore(session.subscribe, session.commands)
  const { revision } = useSyncExternalStore(session.subscribe, session.state)
  const currentPage = useCurrentPage(session) - 1
  const pickerId = useId()
  const request = useRef(0)
  const applying = useRef(false)
  const [lookup, setLookup] = useState<Lookup | null>(null)

  if (!canEditContentText(commands, readOnly, collab) || session.trapped) return null

  const load = async (page: number) => {
    const generation = ++request.current
    const askedRevision = session.state().revision
    setLookup({ status: 'loading', page })
    const found = await session.query(LIST_TEXT_LINES, { page })
    if (request.current !== generation) return
    if (session.state().revision !== askedRevision) {
      setLookup({ status: 'stale', page })
      return
    }
    const ticket = parseSourceLines(found, page, askedRevision)
    setLookup(ticket ? { status: 'ready', page, ticket, selected: null, draft: '', phase: 'idle' } : { status: 'unavailable', page })
  }

  const close = () => {
    if (applying.current) return
    request.current += 1
    setLookup(null)
  }

  const form = lookup?.status === 'ready' ? lookup : null
  const stale = lookup?.status === 'stale' || (form !== null && form.ticket.revision !== revision)
  const line = form?.ticket.lines.find((entry) => entry.line === form.selected)
  const busy = form?.phase === 'applying'
  const ready = Boolean(form && line && validReplacement(line.text, form.draft) && !stale && !busy)
  const apply = async () => {
    if (!form || !line || !ready || applying.current ||
      !canEditContentText(session.commands(), readOnly, collab) ||
      form.ticket.revision !== session.state().revision) return
    applying.current = true
    setLookup({ ...form, phase: 'applying' })
    let accepted = false
    try {
      accepted = await runCommand(session, REPLACE_TEXT_LINE, replacementOf(form.ticket, line, form.draft))
    } catch {
      accepted = false
    } finally {
      applying.current = false
      if (accepted && session.state().revision > form.ticket.revision) close()
      else setLookup({ ...form, phase: 'rejected' })
    }
  }

  return (
    <>
      <ToolbarButton ref={trigger} label={t('office.pdf.contentText.title')} text={t('office.pdf.contentText.title')} icon={FilePenLineIcon} disabled={session.view().pages.length === 0} onClick={() => void load(currentPage)} />
      {lookup ? (
        <Dialog
          open
          onOpenChange={(open) => { if (!open) close() }}
          title={t('office.pdf.contentText.title')}
          description={t('office.pdf.contentText.description', { n: lookup.page + 1 })}
          closeLabel={t('common.close')}
          returnFocus={() => trigger.current?.focus()}
          width={520}
          actions={
            <>
              <Button disabled={busy} onClick={close}>{t('office.pdf.cancel')}</Button>
              {stale || lookup.status === 'unavailable'
                ? <Button variant="filled" disabled={busy} onClick={() => void load(currentPage)}>{t('office.pdf.contentText.reload')}</Button>
                : <Button variant="filled" disabled={!ready} onClick={() => void apply()}>{t('office.pdf.contentText.apply')}</Button>}
            </>
          }
        >
          <div className="grid gap-3" aria-busy={lookup.status === 'loading' || busy}>
            {lookup.status === 'loading' ? <p role="status" className="text-sm text-muted-foreground">{t('office.pdf.contentText.loading')}</p> : null}
            {stale ? <Callout tone="warning">{t('office.pdf.contentText.stale')}</Callout> : null}
            {lookup.status === 'unavailable' ? <Callout tone="warning">{t('office.pdf.contentText.unavailable')}</Callout> : null}
            {form?.ticket.lines.length === 0 && !stale ? <Callout>{t('office.pdf.contentText.empty')}</Callout> : null}
            {form && form.ticket.lines.length > 0 && !stale ? (
              <>
                <div className="grid min-w-0 gap-1">
                  <label htmlFor={pickerId} className="text-xs font-medium text-muted-foreground">{t('office.pdf.contentText.pick')}</label>
                  <PlainSelect id={pickerId} className="w-full min-w-0" value={form.selected ?? ''} disabled={busy} onChange={(event) => {
                    const value = event.target.value
                    const next = value === '' ? undefined : form.ticket.lines.find((entry) => entry.line === Number(value))
                    setLookup({ ...form, selected: next?.line ?? null, draft: next?.text ?? '', phase: 'idle' })
                  }}>
                    <option value="">{t('office.pdf.contentText.choose')}</option>
                    {form.ticket.lines.map((entry) => <option key={entry.line} value={entry.line}>{t('office.pdf.contentText.line', { n: entry.line + 1, text: entry.text })}</option>)}
                  </PlainSelect>
                </div>
                {line ? (
                  <>
                    <div className="grid gap-1">
                      <p className="text-xs font-medium text-muted-foreground">{t('office.pdf.contentText.source')}</p>
                      <p dir="auto" className="text-sm whitespace-pre-wrap wrap-anywhere">{line.text}</p>
                    </div>
                    <TextField
                      label={t('office.pdf.contentText.replacement')}
                      helper={t('office.pdf.contentText.rules', { n: line.text.length })}
                      value={form.draft}
                      disabled={busy}
                      autoComplete="off"
                      spellCheck={false}
                      onChange={(event) => setLookup({ ...form, draft: event.target.value, phase: 'idle' })}
                    />
                    {form.phase === 'rejected' ? <Callout tone="warning">{t('office.pdf.contentText.rejected')}</Callout> : null}
                  </>
                ) : null}
              </>
            ) : null}
            <p className="text-xs text-muted-foreground">{t('office.pdf.contentText.notRedaction')}</p>
          </div>
        </Dialog>
      ) : null}
    </>
  )
}
