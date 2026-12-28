import { createContext, use, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { useBackCloses } from '@/ui/hooks/useBackCloses'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { ListColumn } from '@/ui/ListColumn'
import { Section } from '@/ui/Section'
import { cn } from '@/ui/cn'
import { sectionButtons } from './planning.tsx'
import { useInPlace } from './inPlace.ts'
import type { NodeOf, PartProps } from './part.ts'
import { Filled } from './named.ts'
import { Reader } from './reader.ts'
import type { Session } from './session.ts'

type Column = NodeOf<'ListColumn'>
type Header = NodeOf<'AppHeader'>

const Folds = createContext<string | null>(null)

export function ColumnSection(props: Parameters<typeof Section>[0]) {
  const folds = use(Folds)
  return <Section {...props} remember={folds === null ? undefined : `${folds}:${props.title}`} />
}

type WayBack = { label: string; go: () => void }

function leadingBack(column: Column | undefined, header: Header | undefined): { id: number; name?: string } | undefined {
  if (column) return column.props.open === true && column.events.includes('back') ? { id: column.id, name: column.props.label } : undefined
  return header?.events.includes('back') ? { id: header.id, name: header.props.back } : undefined
}

export function useWayBack(session: Session, column: Column | undefined, header: Header | undefined): WayBack | undefined {
  const t = useT()
  const phone = useIsPhone()
  const list = phone ? leadingBack(column, header) : undefined
  const go = () => void (list && session.emit(list.id, 'back', null))
  useBackCloses(useInPlace(session, list !== undefined), go)
  return list && { label: list.name ? t('plugin.column.back', { name: list.name }) : t('common.back'), go }
}

export function ColumnFrame({ node, column, children }: { node: Column | undefined; column: ReactNode; children: ReactNode }) {
  const phone = useIsPhone()
  return (
    <>
      {column}
      <div data-slot="column-main" className={cn('flex min-h-0 min-w-0 flex-1 flex-col', node && phone && node.props.open !== true && 'hidden')}>
        {children}
      </div>
    </>
  )
}

export function ListColumnPart({ session, node, children }: PartProps<'ListColumn'>) {
  const phone = useIsPhone()
  const reader = use(Reader)
  const [first] = node.children
  const sole = node.children.length === 1 && typeof first === 'number' ? session.node(first) : undefined
  const bare = sole?.type === 'Surface' && sole.props.height === 'fill'
  return (
    <ListColumn label={node.props.label} storageKey={`plugin-column:${session.plugin.id}`} actions={sectionButtons(session, node.id, node.props.actions, node.events)} full={phone} hidden={phone && node.props.open === true} bare={bare}>
      <Folds value={`acloud.fold.${reader}.${session.plugin.id}`}><Filled value={bare}>{children}</Filled></Folds>
    </ListColumn>
  )
}
