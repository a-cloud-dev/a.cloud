import { createContext, use, type ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { ArrowLeftIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { useBackCloses } from '@/ui/hooks/useBackCloses'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { ListColumn } from '@/ui/ListColumn'
import { Section } from '@/ui/Section'
import { cn } from '@/ui/cn'
import { sectionButtons } from './planning.tsx'
import type { Session } from './session.ts'

type Column = Extract<TreeNode, { type: 'ListColumn' }>

export const Reader = createContext(0)
const Folds = createContext<string | null>(null)

export function ColumnSection(props: Parameters<typeof Section>[0]) {
  const folds = use(Folds)
  return <Section {...props} remember={folds === null ? undefined : `${folds}:${props.title}`} />
}

export const ColumnWayBack = createContext<ReactNode>(null)

export function useColumnWayBack(session: Session, node: Column | undefined): ReactNode {
  const t = useT()
  const phone = useIsPhone()
  const shown = phone && node?.props.open === true && node.events.includes('back')
  const back = () => void (node && session.emit(node.id, 'back', null))
  useBackCloses(shown, back)
  return shown ? <IconButton icon={ArrowLeftIcon} label={t('plugin.column.back', { name: node.props.label })} onClick={back} /> : null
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

export function ListColumnPart({ session, node, children }: { session: Session; node: Column; children: ReactNode }) {
  const phone = useIsPhone()
  const reader = use(Reader)
  return (
    <ListColumn label={node.props.label} storageKey={`plugin-column:${session.plugin.id}`} actions={sectionButtons(session, node.id, node.props.actions, node.events)} full={phone} hidden={phone && node.props.open === true}>
      <Folds value={`acloud.fold.${reader}.${session.plugin.id}`}>{children}</Folds>
    </ListColumn>
  )
}
