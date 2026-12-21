import '@/ui/hooks/csp'
import { useReducer, useRef, useSyncExternalStore, type ReactNode } from 'react'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { useSubscription } from '@/ui/hooks/useSubscription'
import { useHotkeys } from '@/ui/hooks/useHotkeys'
import { useScrollBox } from '@/ui/hooks/useScrollBox'
import { useEditorControllers } from '@/ui/hooks/useEditorControllers'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { isApplePlatform } from '@/ui/hooks/platform'
import type { EditorAdapter } from './adapter'
import { EditorContextMenu } from './chrome/EditorContextMenu'
import { EditorPalette } from './chrome/EditorPalette'
import { EditorRibbon } from './chrome/EditorRibbon'
import { SidePanelSheet, SidePanelToggle, useNarrow, useSidePanel } from './chrome/SidePanel'
import { StatusBar } from './chrome/StatusBar'
import type { EngineSession } from './engine/session'
import { isPaletteKey } from './input/keyboard'
import type { EditorLabels } from './labels'
import type { Runner } from './model/commandModel'
import { runCommand } from './model/run'
import { PX_PER_PT, layoutPages, pageAtOffset } from './viewport/layout'
import { PageViewport } from './viewport/PageViewport'
import type { RemoteMark } from './viewport/types'

export type EditorHostProps = {
  session: EngineSession
  adapter: EditorAdapter
  readOnly: boolean
  label: string
  labels: EditorLabels
  actions?: ReactNode
  collab: boolean
  paletteOpen: boolean
  onPaletteOpenChange: (open: boolean) => void
  statusExtra?: ReactNode
  remotes?: readonly RemoteMark[]
}

type UiState = { zoom: number | null; panel: string | null }

function merge(state: UiState, change: Partial<UiState>): UiState {
  return { ...state, ...change }
}

function Editor({ session, adapter, readOnly, label, labels, actions, statusExtra, collab, paletteOpen, onPaletteOpenChange, remotes = [] }: EditorHostProps) {
  const apple = isApplePlatform()
  const phone = useIsPhone()
  const narrow = useNarrow()
  const side = useSidePanel()
  const { format, input, pointer, painter } = useEditorControllers(session, adapter.queries, readOnly, apple)
  const formatState = useSyncExternalStore(format.subscribe, format.get)
  const view = useSyncExternalStore(session.subscribe, session.view)
  const state = useSyncExternalStore(session.subscribe, session.state)
  const scroller = useRef<HTMLDivElement>(null)
  const inputRef = useRef<HTMLTextAreaElement>(null)
  const box = useScrollBox(scroller)
  const [ui, patch] = useReducer(merge, { zoom: null, panel: null })
  const setZoom = (zoom: number) => patch({ zoom })
  const setPalette = onPaletteOpenChange
  const setPanel = (panel: string | null) => patch({ panel })
  const palette = paletteOpen
  const { panel } = ui
  const CanvasPanel = adapter.CanvasPanel && panel === adapter.CanvasPanel.id ? adapter.CanvasPanel.Component : null
  const zoom = ui.zoom ?? (phone ? adapter.zoom.phone : adapter.zoom.initial)
  useSubscription(session.subscribe, () => input.prefetch())
  const trapped = useSyncExternalStore(session.subscribe, () => session.trapped)
  useHotkeys((event) => {
    if (isPaletteKey(event)) {
      event.preventDefault()
      setPalette(true)
    }
  })
  const runner: Runner = { run: (id, params) => runCommand(session, id, params), readOnly, format: formatState, adapter, openPanel: setPanel, labels, collab }
  const css = PX_PER_PT * zoom
  const layout = layoutPages(view.pages, css, box.width)
  const page = pageAtOffset(layout, box.top + box.height / 3) + 1
  const context = { session, readOnly, collab, format: formatState, viewport: { zoom, css, box, page }, panel, setPanel }
  return (
    <div
      className="flex h-full min-h-0 flex-col bg-background text-foreground"
      data-testid="engine-editor"
      onKeyDownCapture={(event) => {
        if (event.target !== inputRef.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229 || !adapter.inputPanelShortcut) return
        const command = adapter.inputPanelShortcut(event.nativeEvent, apple)
        const target = command === undefined ? undefined : adapter.panelCommands[command]
        if (target === undefined) return
        event.preventDefault()
        event.stopPropagation()
        if (!readOnly && !collab && session.commands().some((candidate) => candidate.id === command && candidate.enabled)) setPanel(target)
      }}
    >
      {trapped ? (
        <div className="flex items-center gap-3 px-3 py-2">
          <div className="min-w-0 flex-1"><Callout tone="warning">{labels.trapped}</Callout></div>
          <Button variant="filled" compact onClick={() => void session.recover()}>{labels.recover}</Button>
        </div>
      ) : null}
      <EditorRibbon session={session} runner={runner} apple={apple} extras={Object.fromEntries(Object.entries(adapter.tabExtras).map(([tab, Extra]) => [tab, <Extra key={tab} {...context} />]))} extraWidth={adapter.extraWidth} trailing={<>{!CanvasPanel && narrow && adapter.Rail ? <SidePanelToggle label={labels.sidePanel} open={side.open} onOpenChange={side.setOpen} /> : null}{actions}</>} />
      {adapter.Header ? <adapter.Header {...context} /> : null}
      <div className="flex min-h-0 flex-1">
        {CanvasPanel ? <CanvasPanel {...context} onClose={() => setPanel(null)} /> : <>
          {adapter.Rail && !narrow ? <adapter.Rail {...context} /> : null}
          {adapter.Rail && narrow ? <SidePanelSheet label={labels.sidePanel} open={side.open} onOpenChange={side.setOpen}><adapter.Rail {...context} /></SidePanelSheet> : null}
          {adapter.Canvas ? (
            <div data-testid="engine-canvas" aria-label={labels.context} className="flex min-w-0 flex-1 flex-col">
              <adapter.Canvas {...context} />
            </div>
          ) : (
            <EditorContextMenu session={session} runner={runner} input={input} apple={apple}>
              <div ref={scroller} data-testid="engine-pages" aria-label={labels.context} className="scroll-thin min-w-0 flex-1 overflow-auto bg-muted dark:bg-sidebar">
                <PageViewport session={session} scroller={scroller} inputRef={inputRef} box={box} zoom={zoom} readOnly={readOnly} label={label} painter={painter} input={input} pointer={pointer} remotes={remotes} runner={runner} apple={apple} onPalette={() => setPalette(true)} />
              </div>
            </EditorContextMenu>
          )}
          {panel && adapter.Panel ? <adapter.Panel {...context} panel={panel} onClose={() => { setPanel(null); inputRef.current?.focus() }} /> : null}
        </>}
      </div>
      <StatusBar labels={labels} page={page} pages={view.pages.length} words={state.words} zoom={zoom} min={adapter.zoom.min} max={adapter.zoom.max} steps={adapter.zoom.steps} onZoom={setZoom} readOnly={readOnly} extra={statusExtra} summary={adapter.Status ? <adapter.Status {...context} /> : undefined} />
      <EditorPalette session={session} runner={runner} labels={labels} apple={apple} open={palette} onOpenChange={(next) => { setPalette(next); if (!next) inputRef.current?.focus() }} />
    </div>
  )
}

export function EditorHost(props: EditorHostProps) {
  return <Editor key={props.readOnly ? 'view' : 'edit'} {...props} />
}
