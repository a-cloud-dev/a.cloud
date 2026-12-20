import type { ReactNode } from 'react'
import { MinusIcon, PlusIcon } from 'lucide-react'
import { Menu } from '@/ui/Menu'
import { StatusChip, ToolbarButton } from '@/ui/kit'
import type { EditorLabels } from '../labels'
import { EditorStatusBar } from './WorkspaceLayout'

type Props = { labels: EditorLabels; page: number; pages: number; words: number; zoom: number; min: number; max: number; onZoom: (zoom: number) => void; steps: readonly number[]; readOnly?: boolean; extra?: ReactNode; summary?: ReactNode }

export function StatusBar({ labels, page, pages, words, zoom, min, max, steps, onZoom, readOnly = false, extra, summary }: Props) {
  const lower = [...steps].reverse().find((step) => step < zoom - 0.001)
  const higher = steps.find((step) => step > zoom + 0.001)
  const percent = `${Math.round(zoom * 100)}%`
  return (
    <EditorStatusBar data-testid="engine-status">
      {summary ?? (
        <>
          <span data-testid="engine-status-page">{labels.pageOf(page, pages)}</span>
          <span aria-hidden className="text-border">·</span>
          <span data-testid="engine-status-words">{labels.words(words)}</span>
        </>
      )}
      {readOnly && labels.readOnly ? <StatusChip label={labels.readOnly} signal="gray" /> : null}
      <span className="flex-1" />
      {extra}
      <div className="flex items-center gap-0.5">
        <ToolbarButton label={labels.zoomOut} icon={<MinusIcon className="size-3.5" />} disabled={lower === undefined || zoom <= min} onClick={() => lower !== undefined && onZoom(lower)} />
        <Menu
          align="end"
          side="top"
          trigger={<ToolbarButton label={labels.zoom} text={percent} data-testid="engine-zoom" className="h-dense min-w-12 justify-center px-1.5 text-xs tabular-nums" />}
          entries={steps.map((step) => ({
            id: String(step),
            label: `${Math.round(step * 100)}%`,
            selected: Math.abs(step - zoom) < 0.005,
            onSelect: () => onZoom(step),
          }))}
        />
        <ToolbarButton label={labels.zoomIn} icon={<PlusIcon className="size-3.5" />} disabled={higher === undefined || zoom >= max} onClick={() => higher !== undefined && onZoom(higher)} />
      </div>
    </EditorStatusBar>
  )
}
