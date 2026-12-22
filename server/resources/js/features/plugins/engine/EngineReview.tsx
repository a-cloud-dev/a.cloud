import type { ComponentEngineView, ComponentMigrationView, ComponentReviewView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import type { Ask } from './confirm'
import { CutoverChoice, type Cutover } from './CutoverChoice'
import { changes, matchesReview, requirements, type Change, type Selection } from './engine'
import { ReviewBindings } from './ReviewBindings'
import { ReviewPermissions } from './ReviewPermissions'
import type { EngineActions } from './useEngineActions'

type Props = {
  engine: ComponentEngineView
  review: ComponentReviewView
  names: ReadonlyMap<string, string>
  selection: Selection
  cutover: Cutover
  onCutover: (value: Cutover) => void
  actions: EngineActions
  ask: Ask
}

const CHANGE_LABELS = { added: 'admin.engine.review.added', removed: 'admin.engine.review.removed', replaced: 'admin.engine.review.replaced' } as const

function Changes({ list, names }: { list: Change[]; names: ReadonlyMap<string, string> }) {
  const t = useT()
  if (list.length === 0) return <p className="text-sm text-muted-foreground">{t('admin.engine.review.same')}</p>
  return (
    <ul className="text-sm">
      {list.map((change) => (
        <li key={change.plugin}>{t(CHANGE_LABELS[change.kind], { name: names.get(change.plugin) ?? change.plugin })}</li>
      ))}
    </ul>
  )
}

function Migrations({ list, names }: { list: ComponentMigrationView[]; names: ReadonlyMap<string, string> }) {
  const t = useT()
  if (list.length === 0) return null
  return (
    <>
      <h3 className="text-sm font-semibold">{t('admin.engine.review.migrations')}</h3>
      <ul className="text-sm">
        {list.map((migration) => (
          <li key={`${migration.plugin}:${migration.number}`}>
            {names.get(migration.plugin) ?? migration.plugin}: {migration.number} {migration.name}
          </li>
        ))}
      </ul>
    </>
  )
}

export function EngineReview({ engine, review, names, selection, cutover, onCutover, actions, ask }: Props) {
  const t = useT()
  const isCurrent = matchesReview(selection, engine)
  const revision = engine.runtime?.revision

  const activate = () => {
    if (revision === undefined) return
    const save = () => actions.run('post', '/admin/plugins/components/activate', { artifacts: review.selection, expectedRevision: revision, cutover })
    if (cutover === 'drain') return save()
    ask({ title: t('admin.engine.cutover.revokeTitle'), description: t('admin.engine.cutover.revokeBody'), confirmLabel: t('admin.engine.review.activate'), run: save })
  }

  return (
    <Card title={t('admin.engine.review.title')}>
      <h3 className="text-sm font-semibold">{t('admin.engine.review.permissions')}</h3>
      <ReviewPermissions requirements={requirements(engine)} names={names} actions={actions} />
      <h3 className="text-sm font-semibold">{t('admin.engine.review.bindings')}</h3>
      <ReviewBindings bindings={review.bindings} names={names} actions={actions} />
      <h3 className="text-sm font-semibold">{t('admin.engine.review.changes')}</h3>
      <Changes list={changes(engine.runtime?.active?.order ?? [], review.selection)} names={names} />
      <Migrations list={review.plan?.migrations ?? []} names={names} />
      {review.problem === null ? null : (
        <Callout tone="warning" title={t('admin.engine.review.problem')}>
          <p className="break-words font-mono text-xs">{review.problem}</p>
        </Callout>
      )}
      {isCurrent ? null : <Callout>{t('admin.engine.review.outdated')}</Callout>}
      <CutoverChoice value={cutover} onChange={onCutover} />
      <div className="flex justify-end">
        <Button variant="filled" disabled={actions.busy || !isCurrent || review.plan === null || revision === undefined} onClick={activate}>
          {t('admin.engine.review.activate')}
        </Button>
      </div>
    </Card>
  )
}
