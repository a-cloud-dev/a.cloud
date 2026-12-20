import { useState } from 'react'
import { ArrowDownIcon, ArrowUpIcon, FileInputIcon, LayoutListIcon, RotateCwIcon, Trash2Icon } from 'lucide-react'
import { useT } from '@/i18n'
import type { AdapterContext } from '@/ui/editor/adapter'
import type { EngineSession } from '@/ui/editor/engine/session'
import { runCommand } from '@/ui/editor/model/run'
import { ToolbarButton } from '@/ui/kit'
import { Button } from '@/ui/Button'
import { FileButton } from '@/ui/FileButton'
import { cn } from '@/ui/cn'
import { ResizablePane } from '@/ui/ResizablePane'
import { useNarrow } from '@/ui/editor/chrome/SidePanel'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { RowCheck } from '@/ui/RowCheck'
import { devicePixelRatio } from '@/ui/hooks/usePageRaster'
import { useCropMode } from './CropPanel'
import { bytesToBase64 } from './files'
import { goToPage, useCurrentPage, usePdfView } from './usePdfView'

const WIDTH = 112

function Thumb({ session, page, w, h, revision }: { session: EngineSession; page: number; w: number; h: number; revision: number }) {
  const scale = WIDTH / w
  const pixels = Math.min(2, scale * devicePixelRatio())
  return (
    <canvas
      key={`${page}:${revision}:${w}:${h}`}
      aria-hidden
      data-pdf-thumb={page}
      width={Math.max(1, Math.round(w * pixels))}
      height={Math.max(1, Math.round(h * pixels))}
      className="block bg-white"
      style={{ width: WIDTH, height: h * scale }}
      ref={(canvas) => {
        if (!canvas) return
        void session
          .tile({ page, x: 0, y: 0, w, h, scale: pixels })
          .then((raster) => canvas.isConnected && canvas.getContext('2d')?.putImageData(new ImageData(raster.rgba, raster.width, raster.height), 0, 0))
          .catch(() => canvas.getContext('2d')?.clearRect(0, 0, canvas.width, canvas.height))
      }}
    />
  )
}

export function Rail({ session, readOnly }: AdapterContext) {
  const t = useT()
  const narrow = useNarrow()
  const view = usePdfView(session)
  const here = useCurrentPage(session) - 1
  const [dragging, setDragging] = useState<number | null>(null)
  const [del, setDelete] = useState<{ pages: number[]; revision: number } | null>(null)
  const selected = view.selectedPages.filter((index) => index >= 0 && index < view.pages.length)
  const crop = useCropMode({ session, view, readOnly, selected, narrow })
  const single = selected.length === 1 ? selected[0] : undefined
  const canDelete = !readOnly && selected.length > 0 && selected.length < view.pages.length
  const pick = (page: number) => {
    void runCommand(session, 'page.select', { pages: [page] })
    goToPage(session, page)
  }
  const toggle = (page: number, checked: boolean) => {
    const pages = checked ? [...selected, page].sort((a, b) => a - b) : selected.filter((index) => index !== page)
    void runCommand(session, 'page.select', { pages })
  }
  const move = async (page: number, to: number) => {
    if (readOnly || to < 0 || to >= view.pages.length || to === page) return
    if (await runCommand(session, 'page.move', { pages: [page], to })) pick(to)
  }
  const insert = async (picked: File) => {
    await runCommand(session, 'page.insertFrom', { bytes: bytesToBase64(new Uint8Array(await picked.arrayBuffer())), name: picked.name, at: Math.max(here, ...selected) + 1 })
  }
  const confirmDelete = async () => {
    setDelete(null)
    if (!del || del.revision !== session.state().revision || readOnly || del.pages.length >= view.pages.length) return
    if (await runCommand(session, 'page.delete', { pages: del.pages })) {
      pick(Math.min(del.pages[0], view.pages.length - del.pages.length - 1))
    }
  }
  return (
    <ResizablePane as="nav" storageKey="pdf-rail" side="left" defaultWidth={224} minWidth={192} maxWidth={340} disabled={narrow} aria-label={t('office.pdf.pages')} data-testid="pdf-rail" className={cn('min-h-0 bg-sidebar', narrow ? 'h-full w-full' : 'border-r border-border')}>
      <div className="shrink-0 border-b border-border px-3 py-2">
        <h2 className="flex items-center gap-2 pe-9 text-sm font-medium"><LayoutListIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />{t('office.pdf.pages')}</h2>
        {!readOnly ? <div className="mt-1 text-xs text-muted-foreground" aria-live="polite">{t('office.pdf.pagesSelected', { n: selected.length })}</div> : null}
        {!readOnly ? (
          <div className="mt-2 flex flex-wrap items-center gap-1" role="group" aria-label={t('office.pdf.pageActions')}>
            {crop.panel ? null : (
              <>
                <ToolbarButton label={t('office.pdf.moveUp')} icon={<ArrowUpIcon className="size-4" />} disabled={single === undefined || single === 0} onClick={() => single !== undefined && void move(single, single - 1)} />
                <ToolbarButton label={t('office.pdf.moveDown')} icon={<ArrowDownIcon className="size-4" />} disabled={single === undefined || single >= view.pages.length - 1} onClick={() => single !== undefined && void move(single, single + 1)} />
                <ToolbarButton label={t('office.pdf.rotate')} icon={<RotateCwIcon className="size-4" />} disabled={selected.length === 0} onClick={() => void runCommand(session, 'page.rotate', { pages: selected, degrees: 90 })} />
                <FileButton icon={FileInputIcon} label={t('office.pdf.insertFile')} accept=".pdf,application/pdf" disabled={view.pages.length === 0} onPick={(picked) => void insert(picked)} />
                <ToolbarButton label={t('office.pdf.deletePage')} icon={<Trash2Icon className="size-4" />} disabled={!canDelete} onClick={() => setDelete({ pages: selected, revision: view.revision })} />
              </>
            )}
            {crop.action}
          </div>
        ) : null}
      </div>
      {crop.panel ?? <ol className="min-h-0 flex-1 list-none space-y-2 overflow-y-auto p-2">
        {view.pages.map((page, index) => {
          const checked = selected.includes(index)
          const pageName = t('office.pdf.pageN', { n: index + 1 })
          return (
            <li
              key={index}
              draggable={!readOnly && !narrow}
              onDragStart={() => setDragging(index)}
              onDragEnd={() => setDragging(null)}
              onDragOver={(event) => dragging !== null && event.preventDefault()}
              onDrop={() => {
                if (dragging !== null) void move(dragging, index)
                setDragging(null)
              }}
              className={cn('flex items-start gap-1 rounded-md p-1', checked && !readOnly && 'bg-selected')}
            >
              {!readOnly ? <RowCheck checked={checked} onChange={(next) => toggle(index, next)} label={t('office.pdf.selectPage', { n: index + 1 })} className="m-2 shrink-0" /> : null}
              <Button variant="quiet" data-testid={`pdf-thumb-${index}`} aria-current={index === here ? 'page' : undefined} aria-label={pageName} className="h-auto! min-w-0 flex-1 flex-col items-center gap-1 whitespace-normal p-1" onClick={() => pick(index)}>
                <span className={cn('shrink-0 overflow-hidden rounded-sm border bg-background', index === here ? 'border-primary' : 'border-border')}>
                  <Thumb session={session} page={index} w={page.w} h={page.h} revision={view.revision} />
                </span>
                <span className="max-w-full break-all text-xs text-muted-foreground">{page.label && page.label !== String(index + 1) ? `${pageName} · ${page.label}` : pageName}</span>
              </Button>
            </li>
          )
        })}
      </ol>}
      {del ? <ConfirmDialog title={t('office.pdf.deletePagesTitle')} description={t('office.pdf.deletePagesDescription', { pages: del.pages.map((index) => index + 1).join(', ') })} confirmLabel={t('office.pdf.deletePage')} cancelLabel={t('office.pdf.cancel')} onConfirm={() => void confirmDelete()} onCancel={() => setDelete(null)} /> : null}
    </ResizablePane>
  )
}
