import type { ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { cn } from '@/ui/shadcn/utils'
import type { PartProps } from './part.ts'

type Doc = NonNullable<PropsOf<'RichText'>['value']>

const WRITTEN = ['mb-[0.6em]', 'mt-[1.1em] mb-[0.6em] text-[1.6em] leading-tight', 'mt-[1em] mb-[0.6em] text-[1.3em] leading-[1.3]', 'mt-[0.9em] mb-[0.6em] text-[1.1em] leading-[1.35]']
const SAVED = ['', 'mt-[20pt] mb-[6pt] text-[20pt]', 'mt-[18pt] mb-[6pt] text-[16pt]', 'mt-[16pt] mb-[4pt] text-[14pt]']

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

function Short({ label, placeholder, text }: { label: string; placeholder: string | undefined; text: ReactNode }) {
  return (
    <div aria-busy="true" className="flex flex-col gap-1 text-[14px]">
      {placeholder ? null : <span className="text-xs font-medium text-muted-foreground">{label}</span>}
      <div className="min-h-control rounded-md border border-input bg-background py-1.5 pr-11 pl-3">{text}</div>
    </div>
  )
}

function Bar({ below }: { below: boolean }) {
  return (
    <div className={cn('border-border py-1', below ? 'mt-3 border-t' : 'mb-3 border-b')}>
      <div className="h-control" />
    </div>
  )
}

export function RichTextPlace({ node: { props, events } }: PartProps<'RichText'>) {
  const lines = props.value ? linesOf(props.value) : []
  const writes = events.includes('change') && !props.readOnly
  const below = props.tools === 'below'
  const saves = !writes && !props.readOnly && !props.session && events.includes('save')
  const text = lines.map((line, at) => <Line key={at} node={line} looks={saves ? SAVED : WRITTEN} />)
  if (writes && props.variant === 'field' && props.tools === 'marked') return <Short label={props.label} placeholder={props.placeholder} text={lines.length > 0 ? text : <p className="m-0 leading-[1.45] text-subtle">{props.placeholder ?? '\u00a0'}</p>} />
  if (saves && !lines.some((line) => textOf(line).trim())) return <Empty placeholder={props.placeholder} />
  if (saves) return <div aria-busy="true" className="-mx-3 px-3 py-1 text-[14px] whitespace-pre-wrap">{text}</div>
  return (
    <div aria-busy="true" className="text-[14px] whitespace-pre-wrap">
      {props.readOnly && props.contents && lines.filter((line) => line.type === 'heading').length > 2 ? <div className="mb-4 h-dense md:hidden" /> : null}
      {writes && !below ? <Bar below={false} /> : null}
      <div className={cn(writes && 'min-h-24')}>{text}</div>
      {writes && below ? <Bar below /> : null}
    </div>
  )
}
