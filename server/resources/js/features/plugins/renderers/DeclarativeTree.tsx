import { Button } from '@/ui/Button'
import { Frame } from '@/ui/Box'
import { Properties, Property, StatusChip } from '@/ui/kit'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import type { PluginUiNode } from '@/ui/hooks/usePluginBridge'

type Props = {
  nodes: readonly PluginUiNode[]
  busy?: boolean
  onAction: (action: string, payload: unknown) => void
}

export function DeclarativeTree({ nodes, busy = false, onAction }: Props) {
  return (
    <div className="flex flex-col gap-2">
      {nodes.map((node, index) => (
        <NodeView key={index} node={node} busy={busy} onAction={onAction} />
      ))}
    </div>
  )
}

function NodeView({ node, busy, onAction }: { node: PluginUiNode; busy: boolean; onAction: (action: string, payload: unknown) => void }) {
  switch (node.kind) {
    case 'text':
      return (
        <p className={node.strong ? 'text-sm font-medium text-foreground' : node.muted ? 'text-xs text-muted-foreground' : 'text-sm text-foreground'}>
          {node.text}
        </p>
      )
    case 'badge':
      return <StatusChip tone={node.tone ?? 'neutral'} label={node.label} />
    case 'button':
      return (
        <Button
          variant={node.primary ? 'filled' : 'outlined'}
          compact
          disabled={busy}
          onClick={() => onAction(node.action, node.payload ?? {})}
        >
          {node.label}
        </Button>
      )
    case 'metric':
      return (
        <Frame tone="muted" className="flex flex-col gap-0.5 px-3 py-2">
          <span className="text-xs text-muted-foreground">{node.label}</span>
          <span className="text-base font-semibold tabular-nums text-foreground">{node.value}</span>
        </Frame>
      )
    case 'properties':
      return (
        <Properties>
          {node.items.map((item, idx) => (
            <Property key={idx} label={item.label}>
              {item.value}
            </Property>
          ))}
        </Properties>
      )
    case 'table':
      return (
        <Frame tone="card" className="overflow-x-auto">
          <Table>
            <TableHeader>
              <TableRow>
                {node.columns.map((col, idx) => (
                  <TableHead key={idx}>{col}</TableHead>
                ))}
              </TableRow>
            </TableHeader>
            <TableBody>
              {node.rows.map((row, rIdx) => (
                <TableRow key={rIdx}>
                  {row.map((cell, cIdx) => (
                    <TableCell key={cIdx}>{cell}</TableCell>
                  ))}
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Frame>
      )
    case 'stack':
      return (
        <div className={node.direction === 'row' ? 'flex flex-wrap items-center gap-2' : 'flex flex-col gap-2'}>
          {node.children.map((child, idx) => (
            <NodeView key={idx} node={child} busy={busy} onAction={onAction} />
          ))}
        </div>
      )
  }
}
