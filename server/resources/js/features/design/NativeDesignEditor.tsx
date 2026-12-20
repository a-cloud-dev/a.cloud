import { useReducer, useRef, type KeyboardEvent } from 'react'
import { BoxIcon, EyeOffIcon, FileIcon, FrameIcon, HandIcon, LayersIcon, LockKeyholeIcon, MinusIcon, MousePointer2Icon, PanelRightIcon, PlusIcon, Redo2Icon, ScanIcon, SquareIcon, TypeIcon, Undo2Icon, XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { cn } from '@/ui/cn'
import { Button, IconButton } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Drawer } from '@/ui/Drawer'
import { Icon } from '@/ui/Icon'
import { Menu } from '@/ui/Menu'
import { ResizablePane } from '@/ui/ResizablePane'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { LayersTree } from '@/ui/editor/LayersTree'
import { RowButton } from '@/ui/kit'
import { isTypingTarget } from '@/ui/hooks/useHotkeys'
import { EditorStatusBar, EditorToolBar, EditorWorkArea, EditorWorkspace } from '@/ui/editor/chrome/WorkspaceLayout'
import { DesignCanvas } from './DesignCanvas'
import { DesignTextDialog } from './DesignTextDialog'
import { DesignInspector } from './DesignInspector'
import { paintBox, editableLayer, rectEditable } from './geometry'
import type { DesignAction, DesignBounds, DesignPoint, DesignRender, DesignSnapshot, DesignTool, RunDesignAction } from './model'

export type NativeDesignEditorProps = {
  snapshot: DesignSnapshot
  render: DesignRender | null
  readOnly: boolean
  authoring?: boolean
  busy?: boolean
  selectedId: string | null
  onSelect: (id: string | null) => void
  run: RunDesignAction
}

const layerIcon = { rectangle: SquareIcon, frame: FrameIcon, text: TypeIcon, group: LayersIcon } as const
function glyph(kind: string) {
  if (kind === 'rectangle') return layerIcon.rectangle
  if (kind === 'frame') return layerIcon.frame
  if (kind === 'text') return layerIcon.text
  if (kind === 'group') return layerIcon.group
  return BoxIcon
}

const zoomSteps = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4]
const origin = { x: 0, y: 0 }

type TextDraft = { point: DesignPoint } | { id: string; characters: string }

type UiState = {
  draft: TextDraft | null
  tool: DesignTool
  panel: 'layers' | 'inspector' | null
  zoom: number
  pan: DesignPoint
  camera: DesignBounds | null
  failed: DesignAction['op'] | null
}
const initial: UiState = { tool: 'select', panel: null, zoom: 1, pan: origin, camera: null, failed: null, draft: null }
function mergeUi(state: UiState, update: Partial<UiState>): UiState {
  return { ...state, ...update }
}

export function NativeDesignEditor({ snapshot, render, readOnly, authoring = false, busy, selectedId, onSelect, run }: NativeDesignEditorProps) {
  const t = useT()
  const [{ tool, panel, zoom, pan, camera, failed, draft }, patch] = useReducer(mergeUi, initial)
  const layersTrigger = useRef<HTMLButtonElement>(null)
  const textTrigger = useRef<HTMLElement | SVGElement | null>(null)
  const inspectorTrigger = useRef<HTMLButtonElement>(null)
  const setTool = (tool: DesignTool) => patch({ tool })
  const setPanel = (panel: UiState['panel']) => patch({ panel })
  const setPan = (pan: DesignPoint) => patch({ pan, camera: camera ?? paintBox(render) })
  const editable = !readOnly && !busy
  const layer = snapshot.layers.find((item) => item.id === selectedId)
  const page = snapshot.pages.find((item) => item.id === snapshot.pageId)
  const pagesLabel = t('design.workspace.pages')
  const layersLabel = t('design.workspace.layers')
  const propertiesLabel = t('design.workspace.properties')
  const fitLabel = t('design.workspace.fit')

  function fit() {
    patch({ pan: origin, zoom: 1, camera: null })
  }

  function adjustZoom(direction: 1 | -1) {
    patch({ zoom: direction === 1 ? zoomSteps.find((n) => n > zoom) ?? zoom : zoomSteps.findLast((n) => n < zoom) ?? zoom, camera: camera ?? paintBox(render) })
  }

  async function action(command: DesignAction) {
    if (busy || (readOnly && command.op !== 'page.select')) return
    patch({ failed: null, camera: camera ?? paintBox(render) })
    try {
      const next = await run(command)
      if (command.op === 'page.select') {
        onSelect(null)
        fit()
      } else if ((command.op === 'rectangle.create' || command.op === 'frame.create' || command.op === 'text.create') && next?.createdId) {
        onSelect(next.createdId)
        setTool('select')
      }
      return next
    } catch {
      patch({ failed: command.op })
    }
  }

  function keys(event: KeyboardEvent) {
    if (event.defaultPrevented || isTypingTarget(event.target)) return
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'z' && editable) {
      event.preventDefault()
      if (event.shiftKey ? snapshot.canRedo : snapshot.canUndo) action({ op: event.shiftKey ? 'redo' : 'undo' })
      return
    }
    if (event.metaKey || event.ctrlKey || event.altKey || event.repeat) return
    const key = event.key.toLowerCase()
    if (!panel && (key === '0' || key === '+' || key === '=' || key === '-')) {
      event.preventDefault()
      if (key === '0') fit()
      else adjustZoom(key === '-' ? -1 : 1)
      return
    }
    if (!panel && (key === 'v' || key === 'h' || (key === 'r' && editable) || (authoring && editable && (key === 't' || key === 'f')))) {
      event.preventDefault()
      setTool(key === 'v' ? 'select' : key === 'h' ? 'pan' : key === 't' ? 'text' : key === 'f' ? 'frame' : 'rectangle')
    }
  }

  const layerTree = () => (
    <div className="min-w-0 flex-1 overflow-y-auto">
      <section aria-label={pagesLabel} className="grid gap-1 border-b border-border px-3 py-2">
        <h2 className="px-1 text-xs font-semibold">{pagesLabel}</h2>
        {snapshot.pages.map((item) => (
          <RowButton key={item.id} disabled={busy} aria-current={item.id === snapshot.pageId ? 'page' : undefined} onClick={() => action({ op: 'page.select', args: { id: item.id } })} className={cn('px-1.5', item.id === snapshot.pageId && 'bg-selected text-selected-foreground hover:bg-selected')}>
            <Icon icon={FileIcon} size={15} />
            <span className="truncate">{item.name}</span>
          </RowButton>
        ))}
      </section>
      <section aria-label={layersLabel} className="grid gap-1 px-3 py-2">
        <div className="flex items-center justify-between gap-2 px-1">
          <h2 className="text-xs font-semibold">{layersLabel}</h2>
          <span className="text-xs text-muted-foreground">{snapshot.layers.length}</span>
        </div>
        {snapshot.layers.length ? (
          <LayersTree
            label={layersLabel}
            selected={selectedId}
            onSelect={(id) => { onSelect(id); setPanel(null) }}
            expandLabel={(name) => t('design.workspace.expand', { name })}
            collapseLabel={(name) => t('design.workspace.collapse', { name })}
            items={snapshot.layers.map((item) => ({
              ...item,
              icon: <Icon icon={glyph(item.kind.toLowerCase())} size={14} />,
              muted: !item.visible,
              description: [
                !item.visible ? t('design.workspace.hidden') : '',
                item.locked ? t('design.workspace.locked') : '',
              ].filter(Boolean).join(', ') || undefined,
              actions: !item.visible || item.locked ? (
                <span className="mr-1.5 flex shrink-0 items-center gap-1 text-muted-foreground">
                  {!item.visible ? <Icon icon={EyeOffIcon} size={13} /> : null}
                  {item.locked ? <Icon icon={LockKeyholeIcon} size={13} /> : null}
                </span>
              ) : null,
            }))}
          />
        ) : <p className="px-1 py-2 text-sm text-muted-foreground">{t('design.workspace.noLayers')}</p>}
      </section>
    </div>
  )
  const typedAuthoring = authoring && (layer?.kind === 'frame' || layer?.kind === 'text')
  const inspector = <DesignInspector layer={layer} canManage={editable} canRename={editable && !layer?.locked}
    canTransform={editable && (typedAuthoring ? editableLayer(layer, snapshot.layers) : rectEditable(layer, snapshot.layers))}
    authoring={authoring} onAction={action} onEditText={(returnFocus) => {
      textTrigger.current = returnFocus
      if (layer?.text && layer.text.characters !== null) patch({ draft: { id: layer.id, characters: layer.text.characters } })
    }} />
  const empty = !snapshot.layers.length && !busy
  const selectedTool = (readOnly && tool !== 'pan') || (!authoring && (tool === 'text' || tool === 'frame')) ? 'select' : tool

  const toolbar = (
    <EditorToolBar label={t('design.workspace.tools')} className="gap-1 border-b border-border lg:grid lg:grid-cols-3">
      <div className="flex items-center gap-1 lg:hidden">
        <IconButton ref={layersTrigger} small icon={LayersIcon} label={layersLabel} aria-expanded={panel === 'layers'} onClick={() => setPanel('layers')} />
        <span aria-hidden className="mx-1 h-5 w-px bg-border" />
      </div>
      <span className="hidden text-xs font-semibold text-muted-foreground lg:block">{t('design.workspace.tools')}</span>
      <div className="flex min-w-0 shrink-0 items-center gap-1 lg:justify-center">
        <SegmentedControl
          label={t('design.workspace.tool')}
          compactOnPhone
          selectedTone="accent"
          value={selectedTool}
          onChange={setTool}
          items={[
            { id: 'select', label: t('design.workspace.select'), icon: MousePointer2Icon, shortcut: 'V' },
            ...(!readOnly ? [{ id: 'rectangle' as const, label: t('design.workspace.rectangle'), icon: SquareIcon, shortcut: 'R' }] : []),
            { id: 'pan', label: t('design.workspace.pan'), icon: HandIcon, shortcut: 'H' },
          ]}
        />
        {authoring && !readOnly ? <Menu align="center"
          trigger={<IconButton small disabled={busy} icon={selectedTool === 'text' ? TypeIcon : selectedTool === 'frame' ? FrameIcon : PlusIcon} label={t('design.workspace.authoringTools')} />}
          entries={[
            { id: 'text', label: t('design.workspace.textTool'), icon: TypeIcon, shortcut: 'T', checked: selectedTool === 'text', onSelect: () => setTool('text') },
            { id: 'frame', label: t('design.workspace.frameTool'), icon: FrameIcon, shortcut: 'F', checked: selectedTool === 'frame', onSelect: () => setTool('frame') },
          ]} /> : null}
        <span aria-hidden className="mx-1 h-5 w-px bg-border" />
        <IconButton small icon={Undo2Icon} label={t('design.workspace.undo')} disabled={!editable || !snapshot.canUndo} onClick={() => action({ op: 'undo' })} />
        <IconButton small icon={Redo2Icon} label={t('design.workspace.redo')} disabled={!editable || !snapshot.canRedo} onClick={() => action({ op: 'redo' })} />
      </div>
      <div className="ml-auto flex items-center gap-1 lg:hidden">
        <IconButton ref={inspectorTrigger} small icon={PanelRightIcon} label={propertiesLabel} aria-expanded={panel === 'inspector'} onClick={() => setPanel('inspector')} />
      </div>
    </EditorToolBar>
  )
  const status = (
    <EditorStatusBar>
      <span className="min-w-0 truncate">{page?.name}</span>
      {snapshot.issues.length ? <span title={snapshot.issues.join('\n')} className="hidden truncate text-signal-amber sm:inline">{t('design.workspace.renderNotes')}</span> : null}
      <div className="ml-auto flex shrink-0 items-center gap-1">
        <IconButton small icon={MinusIcon} label={t('design.workspace.zoomOut')} disabled={zoom === zoomSteps[0]} onClick={() => adjustZoom(-1)} />
        <span className="tabular-nums" aria-label={t('design.workspace.zoom')}>{Math.round(zoom * 100)}%</span>
        <IconButton small icon={PlusIcon} label={t('design.workspace.zoomIn')} disabled={zoom === zoomSteps.at(-1)} onClick={() => adjustZoom(1)} />
        <IconButton small icon={ScanIcon} label={fitLabel} aria-keyshortcuts="0" onClick={fit} />
      </div>
    </EditorStatusBar>
  )

  return (
    <EditorWorkspace
      data-native-design=""
      className="flex-1"
      onKeyDown={keys}
      toolbar={toolbar}
      status={status}
    >
      {failed ? <div className="p-2"><Callout tone="warning">{t('design.workspace.actionFailed')}</Callout></div> : null}
      <EditorWorkArea
        leading={(
          <ResizablePane side="left" storageKey="design-layers" defaultWidth={240} minWidth={192} maxWidth={360} aria-label={layersLabel} className="hidden border-r border-border bg-sidebar lg:flex">
            {layerTree()}
          </ResizablePane>
        )}
        trailing={(
          <ResizablePane side="right" storageKey="design-inspector" defaultWidth={272} minWidth={224} maxWidth={360} aria-label={propertiesLabel} className="hidden border-l border-border bg-sidebar lg:flex">
            <div className="shrink-0 border-b border-border px-4 py-2.5 text-xs font-semibold">{propertiesLabel}</div>
            <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto">{inspector}</div>
          </ResizablePane>
        )}
      >
        <div className="relative flex min-h-0 min-w-0 flex-1 flex-col">
          <DesignCanvas
            key={snapshot.pageId} snapshot={snapshot} render={render} selected={layer} tool={selectedTool}
            editable={editable} authoring={authoring} onText={(point, returnFocus) => { textTrigger.current = returnFocus; patch({ draft: { point } }) }} zoom={zoom} pan={pan} fitBounds={camera ?? paintBox(render)} onPan={setPan} onSelect={onSelect} onAction={action}
          />
          {empty && selectedTool === 'select' ? (
            <div className="pointer-events-none absolute inset-0 grid place-items-center p-4">
              <div className="grid max-w-xs justify-items-center gap-2 text-center">
                <Icon icon={FrameIcon} size={30} className="text-muted-foreground" />
                <p className="text-sm font-semibold">{t('design.workspace.empty')}</p>
                <p className="text-sm text-muted-foreground">{t(readOnly ? 'design.workspace.emptyView' : 'design.workspace.emptyEdit')}</p>
                {!readOnly ? <Button compact variant="outlined" icon={PlusIcon} className="pointer-events-auto" onClick={() => {
                  const box = paintBox(render)
                  action({ op: 'rectangle.create', args: { x: box.x + box.width / 2 - 60, y: box.y + box.height / 2 - 40, width: 120, height: 80 } })
                }}>{t('design.workspace.addRectangle')}</Button> : null}
              </div>
            </div>
          ) : null}
        </div>
      </EditorWorkArea>
      {draft && authoring && !readOnly ? (
        <DesignTextDialog original={'id' in draft ? draft.characters : undefined} busy={busy}
          onCloseAutoFocus={(event) => { event.preventDefault(); textTrigger.current?.focus(); textTrigger.current = null }}
          onCancel={() => patch({ draft: null })} onSubmit={(characters) => {
            const op = 'id' in draft
              ? { op: 'text.update' as const, args: { id: draft.id, characters } }
              : { op: 'text.create' as const, args: { ...draft.point, characters } }
            void action(op).then((next) => { if (next) patch({ draft: null }) })
          }} />
      ) : null}
      {panel ? (
        <Drawer open onOpenChange={(open) => { if (!open) setPanel(null) }} title={panel === 'layers' ? layersLabel : propertiesLabel}
          side={panel === 'layers' ? 'left' : 'right'} className="gap-0 overflow-hidden p-0"
          onCloseAutoFocus={(event) => { event.preventDefault(); (panel === 'layers' ? layersTrigger : inspectorTrigger).current?.focus() }}>
          <div className="flex min-h-11 shrink-0 items-center justify-between border-b border-border px-3">
            <span className="text-sm font-semibold">{panel === 'layers' ? layersLabel : propertiesLabel}</span>
            <IconButton small icon={XIcon} label={t('design.workspace.closePanel')} onClick={() => setPanel(null)} />
          </div>
          {panel === 'layers' ? layerTree() : <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto">{inspector}</div>}
        </Drawer>
      ) : null}
    </EditorWorkspace>
  )
}
