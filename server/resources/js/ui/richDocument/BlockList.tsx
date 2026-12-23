import { cn } from '../shadcn/utils'
import type { BlockEnv } from './env'
import { ImageView } from './ImageView'
import { Spans } from './Spans'
import { TableView } from './TableView'
import type { RichBlock } from './types'

const ALIGN = { left: 'text-left', center: 'text-center', right: 'text-right' }
const INDENT = ['pl-0', 'pl-5', 'pl-10', 'pl-14', 'pl-16']
const QUOTE = ['', 'border-l-2 border-border pl-3', 'border-l-2 border-border pl-6', 'border-l-2 border-border pl-9']

function Line({ block, env }: { block: RichBlock; env: BlockEnv }) {
  const spans = <Spans spans={block.spans ?? []} env={env} />
  if (block.kind === 'heading') return <h3 className={cn('font-semibold whitespace-pre-line', (block.level ?? 1) <= 2 ? 'text-lg' : 'text-base')}>{spans}</h3>
  if (block.kind === 'preformatted') return <pre className="font-mono text-sm whitespace-pre-wrap">{spans}</pre>
  if (block.kind === 'item') {
    return (
      <div className={cn('flex gap-2', INDENT[Math.min(block.level ?? 0, INDENT.length - 1)])}>
        <span className="w-4 shrink-0 text-right text-muted-foreground">{block.marker}</span>
        <span className="min-w-0 flex-1 break-words whitespace-pre-line">{spans}</span>
      </div>
    )
  }
  return <p className="break-words whitespace-pre-line">{spans}</p>
}

function One({ block, env }: { block: RichBlock; env: BlockEnv }) {
  if (block.kind === 'rule') return <hr className="border-border" />
  if (block.kind === 'image' && block.image) return <ImageView image={block.image} env={env} />
  if (block.kind === 'table' && block.table) return <TableView table={block.table} env={env} />
  return <Line block={block} env={env} />
}

export function BlockList({ blocks, env }: { blocks: readonly RichBlock[]; env: BlockEnv }) {
  return (
    <div className="flex flex-col gap-2">
      {blocks.map((block, index) => (
        <div key={index} className={cn(ALIGN[block.align ?? 'left'], QUOTE[Math.min(block.quote ?? 0, QUOTE.length - 1)], (block.quote ?? 0) > 0 && 'text-muted-foreground')}>
          <One block={block} env={env} />
        </div>
      ))}
    </div>
  )
}
