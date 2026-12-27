import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { cn } from '@/ui/shadcn/utils'
import type { PartProps } from './part.ts'

type Doc = NonNullable<PropsOf<'RichText'>['value']>

const WRITTEN = ['mb-[0.6em]', 'mt-[1.1em] mb-[0.6em] text-[1.6em] leading-tight', 'mt-[1em] mb-[0.6em] text-[1.3em] leading-[1.3]', 'mt-[0.9em] mb-[0.6em] text-[1.1em] leading-[1.35]']
const SAVED = ['', 'mt-[20pt] mb-[6pt] text-[20pt]', 'mt-[18pt] mb-[6pt] text-[16pt]', 'mt-[16pt] mb-[4pt] text-[14pt]']

const TOOLS = ['w-8', 'w-8', 'w-30', 'w-8', 'w-8', 'w-8', 'w-8', 'w-8', 'w-8', 'w-8', 'w-22']

const textOf = (node: Doc): string => (node.type === 'hardBreak' ? '\n' : (node.text ?? (node.content ?? []).map(textOf).join('')))

const linesOf = (node: Doc): Doc[] => (node.type === 'paragraph' || node.type === 'heading' || node.type === 'codeBlock' ? [node] : (node.content ?? []).flatMap(linesOf))

function Line({ node, looks }: { node: Doc; looks: readonly string[] }) {
  const level = node.type === 'heading' ? Number(node.attrs?.level ?? 1) : 0
  return <p className={cn('m-0 leading-[1.45]', level > 0 && 'font-semibold', looks[level])}>{textOf(node) || '\u00a0'}</p>
}

function Empty({ placeholder }: { placeholder: string | undefined }) {
  const t = useT()
  return <div className="min-h-16 rounded-md border border-input bg-background px-3 py-2 text-base text-subtle">{placeholder ?? t('plugin.rich.placeholder')}</div>
}

function Bar() {
  return (
    <div className="mb-3 flex flex-wrap gap-0.5 border-b border-border py-1">
      {TOOLS.map((width, at) => (
        <span key={at} className={cn('h-control', width)} />
      ))}
    </div>
  )
}

export function RichTextPlace({ node: { props, events } }: PartProps<'RichText'>) {
  const lines = props.value ? linesOf(props.value) : []
  const writes = events.includes('change') && !props.readOnly
  const saves = !writes && !props.readOnly && !props.session && events.includes('save')
  const text = lines.map((line, at) => <Line key={at} node={line} looks={saves ? SAVED : WRITTEN} />)
  if (saves && !lines.some((line) => textOf(line).trim())) return <Empty placeholder={props.placeholder} />
  if (saves) return <div aria-busy="true" className="-mx-3 px-3 py-1 text-[14px] whitespace-pre-wrap">{text}</div>
  return (
    <div aria-busy="true" className="text-[14px] whitespace-pre-wrap">
      {writes ? <Bar /> : null}
      <div className={cn(writes && 'min-h-24')}>{text}</div>
    </div>
  )
}
