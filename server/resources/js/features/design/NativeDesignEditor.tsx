import { useReducer, type KeyboardEvent } from 'react'
import { BoxIcon, EyeIcon, EyeOffIcon, FileIcon, FrameIcon, HandIcon, LayersIcon, LockKeyholeIcon, MinusIcon, MousePointer2Icon, PanelRightIcon, PlusIcon, Redo2Icon, ScanIcon, SquareIcon, TypeIcon, Undo2Icon, UnlockKeyholeIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { cn } from '@/ui/cn'
import { Button, IconButton } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Drawer } from '@/ui/Drawer'
import { Icon } from '@/ui/Icon'
import { ResizablePane } from '@/ui/ResizablePane'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { LayersTree } from '@/ui/editor/LayersTree'
import { RowButton } from '@/ui/kit'
import { DesignCanvas } from './DesignCanvas'
import { DesignInspector } from './DesignInspector'
import { paintBox, rectEditable } from './geometry'
import type { DesignAction, DesignBounds, DesignPoint, DesignRender, DesignSnapshot, DesignTool, RunDesignAction } from './model'

export type NativeDesignEditorProps = {
  snapshot: DesignSnapshot
  render: DesignRender | null
  readOnly: boolean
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

type UiState = {
  tool: DesignTool
  panel: 'layers' | 'inspector' | null
  zoom: number
  pan: DesignPoint
  camera: DesignBounds | null
  failed: DesignAction['op'] | null
}
const initial: UiState = { tool: 'select', panel: null, zoom: 1, pan: origin, camera: null, failed: null }
function mergeUi(state: UiState, update: Partial<UiState>): UiState {
  return { ...state, ...update }
}

export function NativeDesignEditor({ snapshot, render, readOnly, busy, selectedId, onSelect, run }: NativeDesignEditorProps) {
  const t = useT()
  const [{ tool, panel, zoom, pan, camera, failed }, patch] = useReducer(mergeUi, initial)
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

  function action(command: DesignAction) {
    if (busy || (readOnly && command.op !== 'page.select')) return
    patch({ failed: null, camera: camera ?? paintBox(render) })
    void run(command).then((next) => {
      if (command.op === 'page.select') {
        onSelect(null)
        fit()
      } else if (command.op === 'rectangle.create' && next?.createdId) {
        onSelect(next.createdId)
        setTool('select')
      }
    }).catch(() => patch({ failed: command.op }))
  }

  function keys(event: KeyboardEvent) {
    if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'z' && editable) {
      event.preventDefault()
      if (event.shiftKey ? snapshot.canRedo : snapshot.canUndo) action({ op: event.shiftKey ? 'redo' : 'undo' })
      return
    }
    if (event.metaKey || event.ctrlKey || event.altKey || event.repeat) return
    const key = event.key.toLowerCase()
    if (key === 'v' || key === 'h' || (key === 'r' && editable)) {
      event.preventDefault()
      setTool(key === 'v' ? 'select' : key === 'h' ? 'pan' : 'rectangle')
    }
  }

  const layerTree = () => (
    <div className="min-w-0 flex-1 overflow-y-auto">
      <section aria-label={pagesLabel} className="grid gap-1 border-b border-border p-2">
        <h2 className="px-1 text-xs font-semibold">{pagesLabel}</h2>
        {snapshot.pages.map((item) => (
          <RowButton key={item.id} disabled={busy} aria-current={item.id === snapshot.pageId ? 'page' : undefined} onClick={() => action({ op: 'page.select', args: { id: item.id } })} className={cn('px-2', item.id === snapshot.pageId && 'bg-selected text-selected-foreground hover:bg-selected')}>
            <Icon icon={FileIcon} size={15} />
            <span className="truncate">{item.name}</span>
          </RowButton>
        ))}
      </section>
      <section aria-label={layersLabel} className="grid gap-1 p-2">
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
              actions: (
                <div className={cn('flex shrink-0 items-center', item.visible && !item.locked && selectedId !== item.id && 'md:opacity-0 md:group-hover/layer:opacity-100 md:group-focus-within/layer:opacity-100')}>
                  <IconButton
                    small icon={item.visible ? EyeIcon : EyeOffIcon}
                    label={t(item.visible ? 'design.workspace.hideLayer' : 'design.workspace.showLayer', { name: item.name })}
                    tabIndex={selectedId === item.id ? 0 : -1} disabled={!editable} onClick={() => action({ op: 'layer.update', args: { id: item.id, visible: !item.visible } })}
                  />
                  <IconButton
                    small icon={item.locked ? LockKeyholeIcon : UnlockKeyholeIcon}
                    label={t(item.locked ? 'design.workspace.unlockLayer' : 'design.workspace.lockLayer', { name: item.name })}
                    tabIndex={selectedId === item.id ? 0 : -1} disabled={!editable} onClick={() => action({ op: 'layer.update', args: { id: item.id, locked: !item.locked } })}
                  />
                </div>
              ),
            }))}
          />
        ) : <p className="px-1 py-2 text-sm text-muted-foreground">{t('design.workspace.noLayers')}</p>}
      </section>
    </div>
  )
  const inspector = <DesignInspector layer={layer} canRename={editable && !layer?.locked} canTransform={editable && rectEditable(layer, snapshot.layers)} onAction={action} />
  const empty = !snapshot.layers.length && !busy
  const selectedTool = readOnly && tool === 'rectangle' ? 'select' : tool

  return (
    <div data-native-design="" className="flex min-h-0 min-w-0 flex-1 flex-col bg-background text-foreground" onKeyDown={keys}>
      <div role="toolbar" aria-label={t('design.workspace.tools')} className="flex min-h-11 shrink-0 items-center gap-1 border-b border-border bg-background px-2">
        <div className="flex items-center gap-1 lg:hidden">
          <IconButton small icon={LayersIcon} label={layersLabel} aria-expanded={panel === 'layers'} onClick={() => setPanel('layers')} />
          <span aria-hidden className="mx-1 h-5 w-px bg-border" />
        </div>
        <SegmentedControl
          label={t('design.workspace.tool')}
          compactOnPhone
          value={selectedTool}
          onChange={setTool}
          items={[
            { id: 'select', label: t('design.workspace.select'), icon: MousePointer2Icon, shortcut: 'V' },
            ...(!readOnly ? [{ id: 'rectangle' as const, label: t('design.workspace.rectangle'), icon: SquareIcon, shortcut: 'R' }] : []),
            { id: 'pan', label: t('design.workspace.pan'), icon: HandIcon, shortcut: 'H' },
          ]}
        />
        <span aria-hidden className="mx-1 h-5 w-px bg-border" />
        <IconButton small icon={Undo2Icon} label={t('design.workspace.undo')} disabled={!editable || !snapshot.canUndo} onClick={() => action({ op: 'undo' })} />
        <IconButton small icon={Redo2Icon} label={t('design.workspace.redo')} disabled={!editable || !snapshot.canRedo} onClick={() => action({ op: 'redo' })} />
        <div className="ml-auto flex items-center gap-1 lg:hidden">
          <IconButton small icon={PanelRightIcon} label={propertiesLabel} aria-expanded={panel === 'inspector'} onClick={() => setPanel('inspector')} />
        </div>
      </div>
      {failed ? <div className="p-2"><Callout tone="warning">{t('design.workspace.actionFailed')}</Callout></div> : null}
      <div className="flex min-h-0 min-w-0 flex-1">
        <ResizablePane side="left" storageKey="design-layers" defaultWidth={224} minWidth={192} maxWidth={360} aria-label={layersLabel} className="hidden border-r border-border bg-sidebar lg:flex">
          {layerTree()}
        </ResizablePane>
        <div className="relative flex min-h-0 min-w-0 flex-1 flex-col">
          <DesignCanvas
            key={snapshot.pageId} snapshot={snapshot} render={render} selected={layer} tool={selectedTool}
            editable={editable} zoom={zoom} pan={pan} fitBounds={camera ?? paintBox(render)} onPan={setPan} onSelect={onSelect} onAction={action}
          />
          {empty && selectedTool !== 'rectangle' && selectedTool !== 'pan' ? (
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
        <ResizablePane side="right" storageKey="design-inspector" defaultWidth={248} minWidth={220} maxWidth={360} aria-label={propertiesLabel} className="hidden border-l border-border bg-sidebar lg:flex">
          <div className="shrink-0 border-b border-border px-3 py-2.5 text-xs font-semibold">{propertiesLabel}</div>
          <div className="min-h-0 flex-1 overflow-y-auto">{inspector}</div>
        </ResizablePane>
      </div>
      <footer className="flex min-h-9 shrink-0 items-center gap-2 border-t border-border bg-sidebar px-2 text-xs text-muted-foreground">
        <span className="min-w-0 truncate">{page?.name}</span>
        {snapshot.issues.length ? <span title={snapshot.issues.join('\n')} className="hidden truncate text-signal-amber sm:inline">{t('design.workspace.renderNotes')}</span> : null}
        <div className="ml-auto flex shrink-0 items-center gap-1">
          <IconButton small icon={MinusIcon} label={t('design.workspace.zoomOut')} disabled={zoom === zoomSteps[0]} onClick={() => adjustZoom(-1)} />
          <span className="tabular-nums" aria-label={t('design.workspace.zoom')}>{Math.round(zoom * 100)}%</span>
          <IconButton small icon={PlusIcon} label={t('design.workspace.zoomIn')} disabled={zoom === zoomSteps.at(-1)} onClick={() => adjustZoom(1)} />
          <IconButton small icon={ScanIcon} label={fitLabel} onClick={fit} />
        </div>
      </footer>
      {panel ? <Drawer open onOpenChange={(open) => { if (!open) setPanel(null) }} title={panel === 'layers' ? layersLabel : propertiesLabel} side={panel === 'layers' ? 'left' : 'right'}>
        {panel === 'layers' ? layerTree() : inspector}
      </Drawer> : null}
    </div>
  )
}
