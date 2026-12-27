import { useState } from 'react'
import { router } from '@inertiajs/react'
import { DownloadIcon, ExternalLinkIcon } from 'lucide-react'
import type { AiBlockActionResponse, AiVisualBlock } from '@/types/api'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { Frame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { StatusChip } from '@/ui/kit'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { notify } from '@/ui/dom/snackbar'

const SERIES_COLORS = ['var(--color-primary)', '#16a34a', '#d97706', '#7c3aed', '#0891b2'] as const

function BarChart({ block }: { block: AiVisualBlock }) {
  const first = block.series[0]
  if (!first || first.values.length === 0) return null
  const max = Math.max(...block.series.flatMap((s) => s.values), 1)
  return (
    <div className="flex flex-col gap-2">
      <svg viewBox="0 0 320 128" className="h-32 w-full" role="img" aria-label={block.title}>
        {first.values.map((val, idx) => {
          const count = Math.max(first.values.length, 1)
          const slot = 300 / count
          const barW = Math.max(12, Math.min(36, slot - 10))
          const x = 10 + idx * slot + (slot - barW) / 2
          const h = Math.max(4, (val / max) * 90)
          const y = 100 - h
          return (
            <g key={idx}>
              <rect x={x} y={y} width={barW} height={h} rx={3} fill={SERIES_COLORS[0]} opacity={0.9} />
              <text x={x + barW / 2} y={118} textAnchor="middle" fontSize={9} fill="currentColor" opacity={0.7}>
                {(block.labels[idx] ?? String(idx + 1)).slice(0, 10)}
              </text>
            </g>
          )
        })}
      </svg>
      {block.series.length > 1 ? (
        <div className="flex flex-wrap gap-2 text-xs text-muted-foreground">
          {block.series.map((s, idx) => (
            <span key={idx} className="inline-flex items-center gap-1">
              <span className="inline-block size-2 rounded-full" style={{ backgroundColor: SERIES_COLORS[idx % SERIES_COLORS.length] }} />
              {s.name}
            </span>
          ))}
        </div>
      ) : null}
    </div>
  )
}

function LineChart({ block }: { block: AiVisualBlock }) {
  const first = block.series[0]
  if (!first || first.values.length === 0) return null
  const max = Math.max(...block.series.flatMap((s) => s.values), 1)
  const count = Math.max(first.values.length - 1, 1)
  return (
    <svg viewBox="0 0 320 120" className="h-28 w-full" role="img" aria-label={block.title}>
      {block.series.map((series, sIdx) => {
        const points = series.values
          .map((val, idx) => `${16 + (idx / count) * 288},${100 - (val / max) * 86}`)
          .join(' ')
        return (
          <polyline
            key={sIdx}
            fill="none"
            stroke={SERIES_COLORS[sIdx % SERIES_COLORS.length]}
            strokeWidth={2}
            points={points}
          />
        )
      })}
    </svg>
  )
}

function KpiGrid({ block }: { block: AiVisualBlock }) {
  const items = block.rows.length > 0
    ? block.rows.map((row) => ({ label: row[0] ?? '', value: row[1] ?? '' }))
    : block.labels.map((label, idx) => ({ label, value: String(block.series[0]?.values[idx] ?? '') }))
  return (
    <div className="grid grid-cols-2 gap-2">
      {items.map((item, idx) => (
        <Frame key={idx} tone="muted" className="flex flex-col gap-0.5 px-2.5 py-2">
          <span className="truncate text-xs text-muted-foreground">{item.label}</span>
          <span className="text-sm font-semibold tabular-nums text-foreground">{item.value}</span>
        </Frame>
      ))}
    </div>
  )
}

function DataTable({ block }: { block: AiVisualBlock }) {
  return (
    <div className="overflow-x-auto">
      <Table>
        <TableHeader>
          <TableRow>
            {block.columns.map((col, idx) => (
              <TableHead key={idx}>{col}</TableHead>
            ))}
          </TableRow>
        </TableHeader>
        <TableBody>
          {block.rows.map((row, rIdx) => (
            <TableRow key={rIdx}>
              {row.map((cell, cIdx) => (
                <TableCell key={cIdx}>{cell}</TableCell>
              ))}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}

export function AiVisualBlockView({ block }: { block: AiVisualBlock }) {
  const t = useT()
  const [busy, setBusy] = useState(false)
  const [exportedHref, setExportedHref] = useState<string | null>(null)

  const exportBlock = async () => {
    setBusy(true)
    try {
      const response = await call<AiBlockActionResponse>('post', '/ai/block/action', {
        action: 'export_drive_csv',
        blockKind: 'visual',
        payload: block,
      })
      notify(t('shell.ai.savedAs', { name: response.savedAs }))
      setExportedHref(response.href)
    } catch {
      notify(t('shell.ai.failed'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Frame tone="card" className="flex flex-col gap-2.5 p-3">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-semibold text-foreground">{block.title}</span>
        <StatusChip tone="neutral" label={block.visualKind} />
      </div>
      {block.visualKind === 'chart' ? (
        block.chartType === 'line' || block.chartType === 'area' ? (
          <LineChart block={block} />
        ) : (
          <BarChart block={block} />
        )
      ) : block.visualKind === 'kpi_grid' ? (
        <KpiGrid block={block} />
      ) : block.visualKind === 'diagram' && block.diagramSource ? (
        <pre className="overflow-x-auto rounded-md bg-muted p-2 text-xs text-foreground">{block.diagramSource}</pre>
      ) : (
        <DataTable block={block} />
      )}
      {block.exportable ? (
        <div className="flex flex-wrap items-center gap-1.5 border-t border-border pt-2">
          <Button variant="outlined" compact icon={DownloadIcon} disabled={busy} onClick={() => void exportBlock()}>
            {t('shell.ai.exportDrive')}
          </Button>
          {exportedHref ? (
            <Button variant="text" compact icon={ExternalLinkIcon} onClick={() => router.visit(exportedHref)}>
              {t('shell.ai.openItem')}
            </Button>
          ) : null}
        </div>
      ) : null}
    </Frame>
  )
}
