import { useId, useState, useSyncExternalStore, type MouseEvent } from 'react'
import { createPortal } from 'react-dom'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import type { AdapterContext } from '@/ui/editor/adapter'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { PlainInput } from '@/ui/Fields'
import { ContentTextList, NotRedaction, TextReplacementActions, focusTextTool, useTextEditAvailable, useTextReplacement } from './ContentTextDialog'
import { CONTENT_TEXT_PANEL, inlineLineBox, lineViewRect, LIST_TEXT_LINES, parseSourceLines, type SourceLine, type SourceLines } from './contentText'
import { useCurrentPage } from './usePdfView'

type Lookup = { page: number; revision: number; ticket: SourceLines | null }

export function useContentTextMode(context: AdapterContext) {
  const { session, panel, setPanel } = context
  const allowed = useTextEditAvailable(context)
  const { revision } = useSyncExternalStore(session.subscribe, session.state)
  const page = useCurrentPage(session) - 1
  const active = panel === CONTENT_TEXT_PANEL && allowed
  const lookup = useAsyncResult<Lookup | null>(active ? `${page}:${revision}` : null, async (_, signal) => {
    const display = await session.query(LIST_TEXT_LINES, { page, includeViewRects: true })
    const raw = display ?? (signal.aborted ? null : await session.query(LIST_TEXT_LINES, { page }))
    return { page, revision, ticket: parseSourceLines(raw, page, revision) }
  }, null, 0)
  const [actions, setActions] = useState<HTMLDivElement | null>(null)
  const ready = active && lookup?.page === page && lookup.revision === revision
  return {
    active,
    actions,
    setActions,
    page,
    pending: active && !ready,
    ticket: ready ? lookup.ticket : null,
    close: () => { setPanel?.(null); focusTextTool(session) },
  }
}

type Mode = ReturnType<typeof useContentTextMode>
type LineTarget = { line: SourceLine; trigger: HTMLButtonElement }

export function ContentTextHint({ mode, openList, listOpen }: { mode: Mode; openList: () => void; listOpen: boolean }) {
  const t = useT()
  const { close, setActions, pending, ticket } = mode
  const hasLines = Boolean(ticket?.lines.length)
  return (
    <div className="shrink-0 border-b border-border bg-sidebar px-3" data-testid="pdf-text-mode">
      <div className="flex h-row items-center gap-2 text-sm text-muted-foreground">
        <div ref={setActions} className="peer contents" />
        <div className="hidden min-w-0 flex-1 items-center gap-2 peer-empty:flex">
          <span className="min-w-0 flex-1 truncate" role="status">
            {t(pending ? 'office.pdf.contentText.loading' : hasLines ? 'office.pdf.contentText.pickOnPage' : ticket ? 'office.pdf.contentText.empty' : 'office.pdf.contentText.unavailable')}
          </span>
          {hasLines ? <Button compact variant="quiet" onClick={openList}>{t('office.pdf.contentText.openList')}</Button> : null}
          <Button compact variant="quiet" onClick={close}>{t('office.pdf.contentText.done')}</Button>
        </div>
      </div>
      {listOpen ? null : <div className="pb-2"><NotRedaction /></div>}
    </div>
  )
}

export function ContentTextTargets({ context, ticket, width, height, css, rotation, actions }: {
  context: AdapterContext; ticket: SourceLines; width: number; height: number; css: number; rotation: number; actions: HTMLDivElement | null
}) {
  const t = useT()
  const [target, choose] = useState<LineTarget | null>(null)
  const show = (event: MouseEvent<HTMLButtonElement>, line: SourceLine) => {
    choose({ line, trigger: event.currentTarget })
  }
  return (
    <>
      {ticket.lines.map((line) => {
        const rect = lineViewRect(line, width, height)
        if (!rect) return null
        const [x, y, w, h] = rect
        const editing = target?.line.line === line.line
        return (
          <Button variant="quiet" key={line.line} type="button" data-pdf-control data-pdf-source-line={line.line}
            aria-label={t('office.pdf.contentText.editLine', { text: line.text })} tabIndex={editing ? -1 : undefined} disabled={target !== null && !editing}
            onClick={(event) => show(event, line)} onDoubleClick={(event) => event.stopPropagation()}
            className="absolute cursor-text rounded-sm bg-primary/10 outline-1 outline-primary/60 hover:bg-primary/25 focus-visible:outline-2 focus-visible:outline-primary"
            style={{ left: x * css, top: y * css, width: w * css, height: h * css, padding: 0 }} />
        )
      })}
      {target && actions ? <InlineLine key={target.line.line} context={context} ticket={ticket} target={target}
        css={css} rotation={rotation} actions={actions}
        discard={() => { choose(null); target.trigger.focus({ preventScroll: true }) }}
        committed={() => { choose(null); focusTextTool(context.session) }} /> : null}
    </>
  )
}

function InlineLine({ context, ticket, target, css, rotation, actions, discard, committed }: {
  context: AdapterContext; ticket: SourceLines; target: LineTarget; css: number; rotation: number; actions: HTMLDivElement;
  discard: () => void; committed: () => void
}) {
  const t = useT()
  const details = useId()
  const replacement = useTextReplacement(context, ticket, target.line, committed)
  const focus = (input: HTMLInputElement | null) => {
    input?.focus({ preventScroll: true })
    input?.select()
  }
  const rect = target.line.viewRect
  if (!rect) return null
  const { left, top, width, height, turn } = inlineLineBox(rect, css, rotation)
  const rejected = replacement.phase === 'rejected'
  const explanation = t(rejected ? 'office.pdf.contentText.rejected' : 'office.pdf.contentText.inlineKeys')
  return (
    <>
      <PlainInput ref={focus} type="text" data-pdf-control data-pdf-inline-replacement
        aria-label={t('office.pdf.contentText.replacement')} aria-describedby={details} aria-invalid={rejected || undefined}
        value={replacement.draft} readOnly={replacement.busy || replacement.stale} autoComplete="off" spellCheck={false} enterKeyHint="done"
        className="absolute z-10 rounded-none border-0 bg-white text-black shadow-none ring-1 ring-primary focus-visible:ring-2"
        style={{ left, top, width, height, fontSize: height * .88, lineHeight: `${height}px`, padding: 0, transform: `rotate(${turn}deg)` }}
        onChange={(event) => replacement.setDraft(event.target.value)}
        onDoubleClick={(event) => event.stopPropagation()}
        onKeyDown={(event) => {
          if (event.key === 'Escape') {
            event.stopPropagation()
            if (!replacement.busy) discard()
          }
          if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
            event.preventDefault()
            void replacement.apply()
          }
        }} />
      {createPortal(
        <>
          <span id={details} role={rejected ? 'alert' : 'status'} className="min-w-0 flex-1 truncate text-xs" title={explanation}>{explanation}</span>
          <div className="flex shrink-0 items-center gap-1"><TextReplacementActions replacement={replacement} cancel={discard} /></div>
        </>,
        actions,
      )}
    </>
  )
}

export function ContentTextListFallback({ context, mode, close }: { context: AdapterContext; mode: Mode; close: () => void }) {
  if (!mode.ticket || mode.ticket.lines.length === 0) return null
  return <ContentTextList context={context} ticket={mode.ticket} close={close} restore={() => focusTextTool(context.session)} />
}
