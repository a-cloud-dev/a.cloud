import { placeOf } from '@/ui/dom/bringIntoSight'
import { ColumnSection } from './listColumn.tsx'
import { useDraft } from './draft.ts'
import { Marks } from './marks.tsx'
import type { PartProps } from './part.ts'
import { sectionButtons } from './planning.tsx'

export function RemoteSection({ session, node, children }: PartProps<'Section'>) {
  const { id, props, events } = node
  const { title, hint, facts, actions, short } = props
  const folds = events.includes('fold')
  const [open, onFold] = useDraft(session, id, props.open ?? true, folds, 'fold')
  return (
    <ColumnSection
      place={placeOf(session.plugin.id, id)}
      title={title}
      hint={hint}
      facts={facts ? <Marks session={session} marks={facts} links wrap /> : undefined}
      actions={sectionButtons(session, id, actions, events)}
      fold={folds ? { open, short, onFold } : undefined}
    >
      {children}
    </ColumnSection>
  )
}
