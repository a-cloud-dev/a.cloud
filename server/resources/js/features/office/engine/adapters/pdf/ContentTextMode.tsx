import { useRef, useState, useSyncExternalStore, type MouseEvent, type RefObject } from 'react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import type { AdapterContext } from '@/ui/editor/adapter'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { Popover } from '@/ui/Popover'
import { ContentTextList, TextReplacementActions, TextReplacementField, focusTextTool, useTextEditAvailable, useTextReplacement } from './ContentTextDialog'
import { CONTENT_TEXT_PANEL, lineViewRect, LIST_TEXT_LINES, parseSourceLines, type SourceLine, type SourceLines } from './contentText'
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
  const ready = active && lookup?.page === page && lookup.revision === revision
  return {
    active,
    page,
    pending: active && !ready,
    ticket: ready ? lookup.ticket : null,
    close: () => { setPanel?.(null); focusTextTool(session) },
  }
}

type Mode = ReturnType<typeof useContentTextMode>
type LineTarget = { line: SourceLine; trigger: HTMLButtonElement }

export function ContentTextHint({ mode, openList }: { mode: Mode; openList: () => void }) {
  const t = useT()
  const hasLines = Boolean(mode.ticket?.lines.length)
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-border bg-sidebar px-3 py-1 text-sm text-muted-foreground" data-testid="pdf-text-mode">
      <span className="min-w-24 flex-1" role="status">
        {t(mode.pending ? 'office.pdf.contentText.loading' : hasLines ? 'office.pdf.contentText.pickOnPage' : mode.ticket ? 'office.pdf.contentText.empty' : 'office.pdf.contentText.unavailable')}
      </span>
      {hasLines ? <Button compact variant="quiet" onClick={openList}>{t('office.pdf.contentText.openList')}</Button> : null}
      <Button compact variant="quiet" onClick={mode.close}>{t('office.pdf.contentText.done')}</Button>
    </div>
  )
}

export function ContentTextTargets({ context, ticket, width, height, css }: {
  context: AdapterContext; ticket: SourceLines; width: number; height: number; css: number
}) {
  const t = useT()
  const [target, choose] = useState<LineTarget | null>(null)
  const close = () => choose(null)
  const hit = useRef<HTMLButtonElement | null>(null)
  const show = (event: MouseEvent<HTMLButtonElement>, line: SourceLine) => {
    hit.current = event.currentTarget
    choose({ line, trigger: event.currentTarget })
  }
  return (
    <>
      {ticket.lines.map((line) => {
        const rect = lineViewRect(line, width, height)
        if (!rect) return null
        const [x, y, w, h] = rect
        return (
          <Button variant="quiet" key={line.line} type="button" data-pdf-control data-pdf-source-line={line.line}
            aria-label={t('office.pdf.contentText.editLine', { text: line.text })} aria-haspopup="dialog"
            onClick={(event) => show(event, line)} onDoubleClick={(event) => event.stopPropagation()}
            className="absolute cursor-text rounded-sm bg-primary/10 outline-1 outline-primary/60 hover:bg-primary/25 focus-visible:outline-2 focus-visible:outline-primary"
            style={{ left: x * css, top: y * css, width: w * css, height: h * css, padding: 0 }} />
        )
      })}
      {target ? <LinePopover key={target.line.line} context={context} ticket={ticket} target={target} close={close} anchor={hit} /> : null}
    </>
  )
}

function LinePopover({ context, ticket, target, close, anchor }: {
  context: AdapterContext; ticket: SourceLines; target: LineTarget; close: () => void; anchor: RefObject<HTMLButtonElement | null>
}) {
  const t = useT()
  const replacement = useTextReplacement(context, ticket, target.line, close)
  return (
    <Popover open onOpenChange={(open) => { if (!open && !replacement.busy) close() }} anchorRef={anchor}
      label={t('office.pdf.contentText.title')} side="bottom" size="menu"
      returnFocus={() => target.trigger.isConnected ? target.trigger.focus({ preventScroll: true }) : focusTextTool(context.session)}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.stopPropagation()
          if (!replacement.busy) close()
        }
        if (event.key === 'Enter' && event.target instanceof HTMLInputElement && !event.nativeEvent.isComposing) {
          event.preventDefault()
          void replacement.apply()
        }
      }}>
        <div className="grid gap-2">
          <TextReplacementField line={target.line} replacement={replacement} initialFocus />
          <p className="text-xs text-muted-foreground">{t('office.pdf.contentText.notRedaction')}</p>
          <div className="flex flex-wrap justify-end gap-1"><TextReplacementActions replacement={replacement} cancel={close} /></div>
        </div>
    </Popover>
  )
}

export function ContentTextListFallback({ context, mode, close }: { context: AdapterContext; mode: Mode; close: () => void }) {
  if (!mode.ticket || mode.ticket.lines.length === 0) return null
  return <ContentTextList context={context} ticket={mode.ticket} close={close} restore={() => focusTextTool(context.session)} />
}
