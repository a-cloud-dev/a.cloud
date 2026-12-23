import type { ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { useBackCloses } from '@/ui/hooks/useBackCloses'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { ColumnBack, ListColumn } from '@/ui/ListColumn'
import { cn } from '@/ui/cn'
import { sectionButtons } from './planning.tsx'
import type { Session } from './session.ts'

type Column = Extract<TreeNode, { type: 'ListColumn' }>

type Props = { session: Session; node: Column | undefined; column: ReactNode; children: ReactNode }

export function ColumnFrame({ session, node, column, children }: Props) {
  const t = useT()
  const phone = useIsPhone()
  const open = node?.props.open === true
  const back = node?.events.includes('back') ? () => void session.emit(node.id, 'back', null) : undefined
  useBackCloses(phone && open && back !== undefined, () => back?.())
  return (
    <>
      {column}
      <div data-slot="column-main" className={cn('flex min-h-0 min-w-0 flex-1 flex-col', node && phone && !open && 'hidden')}>
        {node && phone && open && back ? <ColumnBack label={t('plugin.column.back', { name: node.props.label })} title={node.props.label} onBack={back} /> : null}
        {children}
      </div>
    </>
  )
}

export function ListColumnPart({ session, node, children }: { session: Session; node: Column; children: ReactNode }) {
  const phone = useIsPhone()
  return (
    <ListColumn label={node.props.label} storageKey={`plugin-column:${session.plugin.id}`} actions={sectionButtons(session, node.id, node.props.actions, node.events)} full={phone} hidden={phone && node.props.open === true}>
      {children}
    </ListColumn>
  )
}
