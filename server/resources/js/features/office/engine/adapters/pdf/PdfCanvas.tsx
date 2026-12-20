import { useId, useRef, useState } from 'react'
import { useT } from '@/i18n'
import type { AdapterContext } from '@/ui/editor/adapter'
import { runCommand } from '@/ui/editor/model/run'
import { devicePixelRatio } from '@/ui/hooks/usePageRaster'
import { useScrollBox, useScrollTo } from '@/ui/hooks/useScrollBox'
import { useSubscription } from '@/ui/hooks/useSubscription'
import { PAGE_GAP, layoutPages, pageAtOffset, visibleSlots } from '@/ui/editor/viewport/layout'
import { PageFrame } from '@/ui/editor/viewport/PageFrame'
import { TilePainter } from '@/ui/editor/viewport/TilePainter'
import { ContentTextHint, ContentTextListFallback, ContentTextTargets, useContentTextMode } from './ContentTextMode'
import { lineViewRect, type SourceLines } from './contentText'
import { PHONE_CROP_PANEL } from './CropPanel'
import { CropDragLayer } from './CropDragLayer'
import { setCompactCropHost, useCropDrag } from './cropDrag'
import { FieldLayer } from './FieldLayer'
import { editableTabStops, widgetsInReadingOrder, type NamedWidget } from './formWidgets'
import { FindBar } from './FindBar'
import { AnnotationLayer, DraftLayer, MatchLayer } from './Overlays'
import { TextPrompt } from './TextPrompt'
import { toolOf, type PdfAnnotation, type ToolId } from './types'
import { useFormFocus } from './useFormFocus'
import { useGestures, type Pending } from './useGestures'
import { setCurrentPage, useRequestedPage, usePdfView } from './usePdfView'
import type { EngineSession } from '@/ui/editor/engine/session'

const OVERSCAN_PX = 800
const NO_REMOTES: readonly never[] = []

const HINTS: Readonly<Record<ToolId, 'office.pdf.tool.note' | 'office.pdf.tool.freetext' | 'office.pdf.tool.ink' | 'office.pdf.tool.rectangle' | 'office.pdf.tool.oval' | 'office.pdf.tool.line' | 'office.pdf.tool.redact'>> = {
  note: 'office.pdf.tool.note',
  freetext: 'office.pdf.tool.freetext',
  ink: 'office.pdf.tool.ink',
  rectangle: 'office.pdf.tool.rectangle',
  oval: 'office.pdf.tool.oval',
  line: 'office.pdf.tool.line',
  redact: 'office.pdf.tool.redact',
}

function Hint({ tool }: { tool: ToolId }) {
  const t = useT()
  return (
    <div role="status" data-testid="pdf-tool-hint" className="flex min-h-control items-center gap-2 border-b border-border bg-sidebar px-3 text-sm text-muted-foreground">
      {t(HINTS[tool])}
    </div>
  )
}

const painters = new WeakMap<EngineSession, TilePainter>()

function painterOf(session: EngineSession): TilePainter {
  const known = painters.get(session)
  if (known) return known
  const made = new TilePainter(session)
  painters.set(session, made)
  return made
}

export function PdfCanvas(context: AdapterContext) {
  const { session, readOnly, viewport, panel, setPanel } = context
  const t = useT()
  const formScope = useId()
  const view = usePdfView(session)
  const contentText = useContentTextMode(context)
  const cropMode = useCropDrag(session)
  const cropDrag = !readOnly && cropMode?.revision === view.revision ? cropMode : null
  const [{ listTicket, chosen }, pick] = useState<{ listTicket: SourceLines | null; chosen: string | null }>({ listTicket: null, chosen: null })
  const openList = (next: SourceLines | null) => pick((state) => ({ ...state, listTicket: next }))
  const setChosen = (next: string | null) => pick((state) => ({ ...state, chosen: next }))
  const scroller = useRef<HTMLDivElement>(null)
  const box = useScrollBox(scroller)
  const painter = painterOf(session)
  useSubscription(session.subscribe, () => painter.invalidate(null))
  const [pending, setPending] = useState<Pending | null>(null)
  const widgets = widgetsInReadingOrder(view.fields)
  const { wantedField, focusedFieldPage, moveField, fieldFocused } = useFormFocus(editableTabStops(widgets, readOnly))
  const css = viewport.css
  const layout = layoutPages(view.pages, css, box.width)
  const cropPage = panel === PHONE_CROP_PANEL ? cropDrag?.index : undefined
  const isolated = cropPage === undefined ? undefined : view.pages[cropPage]
  const single = isolated ? layoutPages([isolated], css, box.width) : null
  const singleSlot = single?.slots[0]
  const focused = cropPage !== undefined && single && singleSlot ? {
    width: single.width,
    height: Math.max(box.height, single.height),
    slots: [{ ...singleSlot, index: cropPage, top: Math.max(singleSlot.top, (box.height - singleSlot.height) / 2) }],
  } : null
  const mounted = focused?.slots ?? [...visibleSlots(layout, box.top, box.height, OVERSCAN_PX)]
  for (const page of [focusedFieldPage, wantedField?.widget.page]) {
    const slot = page == null ? undefined : layout.slots[page]
    if (!focused && slot && !mounted.some((item) => item.index === slot.index)) mounted.push(slot)
  }
  const slots = mounted.sort((a, b) => a.index - b.index)
  const widgetsByPage = new Map<number, NamedWidget[]>()
  for (const entry of widgets) {
    const group = widgetsByPage.get(entry.widget.page)
    if (group) group.push(entry)
    else widgetsByPage.set(entry.widget.page, [entry])
  }
  const editingPage = view.pages[contentText.page]
  const hasTargets = Boolean(editingPage && contentText.ticket?.lines.some((line) => lineViewRect(line, editingPage.w, editingPage.h)))
  const openTextList = listTicket === contentText.ticket || !hasTargets
  const tool = toolOf(panel)
  const { draft, handlers } = useGestures({ session, layout, css, tool, readOnly, disarm: () => setPanel?.(null), ask: setPending })
  const requested = useRequestedPage(session)
  const requestedSlot = layout.slots[requested.page]
  useScrollTo(scroller, focused ? 0 : requestedSlot ? Math.max(0, requestedSlot.top - PAGE_GAP) : null, requested.token * 2 + Number(focused !== null))
  const hit = view.matches.find((match) => match.current)
  const hitSlot = hit ? layout.slots[hit.page] : undefined
  useScrollTo(scroller, !focused && hit && hitSlot ? Math.max(0, hitSlot.top + hit.y * css - 96) : null, hit ? view.matchIndex + 1 + view.matchCount * 1000 : 0)
  const scale = Math.min(4, css * devicePixelRatio())
  const submit = (text: string) => {
    if (pending) runCommand(session, pending.command, { ...pending.params, text, fontSize: 12 })
    setPending(null)
    setPanel?.(null)
  }
  const selectionByPage = new Map<number, typeof view.selection>()
  for (const rect of view.selection) {
    const list = selectionByPage.get(rect.page)
    if (list) list.push(rect)
    else selectionByPage.set(rect.page, [rect])
  }
  const matchesByPage = new Map<number, typeof view.matches>()
  for (const match of view.matches) {
    const list = matchesByPage.get(match.page)
    if (list) list.push(match)
    else matchesByPage.set(match.page, [match])
  }
  const annotationsByPage = new Map<number, typeof view.annotations>()
  for (const annotation of view.annotations) {
    const list = annotationsByPage.get(annotation.page)
    if (list) list.push(annotation)
    else annotationsByPage.set(annotation.page, [annotation])
  }
  return (
    <div role="presentation" className="flex min-h-0 flex-1 flex-col" onKeyDown={(event) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return
      if (cropDrag && !cropDrag.busy) cropDrag.close()
      else if (contentText.active) contentText.close()
      else {
        setPanel?.(null)
        void runCommand(session, 'select.clear', {})
      }
    }}>
      {contentText.active ? <ContentTextHint mode={contentText} openList={() => openList(contentText.ticket)} /> : null}
      {contentText.active && openTextList ? <ContentTextListFallback context={context} mode={contentText} close={() => {
        openList(null)
        if (!hasTargets) contentText.close()
      }} /> : null}
      {panel === 'find' ? <FindBar session={session} view={view} onClose={() => setPanel?.(null)} /> : null}
      {tool ? <Hint tool={tool} /> : null}
      <div ref={scroller} data-testid="engine-pages" aria-label={t('editor.context')} className="min-w-0 flex-1 overflow-auto bg-muted/40" onScroll={(event) => setCurrentPage(session, (focused?.slots[0]?.index ?? pageAtOffset(layout, event.currentTarget.scrollTop + event.currentTarget.clientHeight / 3)) + 1)}>
        <div data-testid="engine-content" className={tool ? 'relative cursor-crosshair touch-none' : 'relative cursor-text touch-pan-y'} style={{ width: focused?.width ?? layout.width, height: focused?.height ?? layout.height }} {...(contentText.active || cropDrag ? {} : handlers)}>
          {slots.map((slot) => (
            <PageFrame key={slot.index} slot={slot} css={css} scale={scale} box={box} painter={painter} caret={null} selection={selectionByPage.get(slot.index) ?? []} remotes={NO_REMOTES} readOnly={readOnly}>
              <MatchLayer matches={matchesByPage.get(slot.index) ?? []} css={css} />
              <AnnotationLayer
                annotations={annotationsByPage.get(slot.index) ?? []}
                css={css}
                chosen={chosen}
                onChoose={setChosen}
                readOnly={readOnly}
                onDelete={(annotation: PdfAnnotation) => runCommand(session, 'annot.delete', annotation.id ? { '@ref': annotation.id } : { page: annotation.page, index: annotation.index })}
              />
              <FieldLayer widgets={widgetsByPage.get(slot.index) ?? []} page={slot.index} css={css} session={session} readOnly={readOnly}
                target={wantedField?.key ?? null} scope={formScope} move={moveField} setFocusedPage={fieldFocused} />
              {contentText.active && !openTextList && contentText.ticket && hasTargets && editingPage && slot.index === contentText.page ? (
                <ContentTextTargets key={`${slot.index}:${contentText.ticket.revision}`} context={context} ticket={contentText.ticket}
                  width={editingPage.w} height={editingPage.h} css={css} rotation={editingPage.rotation} actions={contentText.actions} />
              ) : null}
              {cropDrag?.index === slot.index && !readOnly ? <CropDragLayer mode={cropDrag} /> : null}
              <DraftLayer draft={draft} css={css} page={slot.index} />
            </PageFrame>
          ))}
        </div>
      </div>
      <div ref={(element) => { setCompactCropHost(session, element) }} />
      {pending ? <TextPrompt title={t(pending.command === 'annot.note' ? 'office.pdf.noteTitle' : 'office.pdf.freeTextTitle')} label={t('office.pdf.text')} onSubmit={submit} onCancel={() => setPending(null)} /> : null}
    </div>
  )
}
