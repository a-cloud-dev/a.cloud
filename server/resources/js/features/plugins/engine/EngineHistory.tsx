import type { ComponentEngineView, ComponentHistoryView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { StatusChip } from '@/ui/kit'
import type { Ask } from './confirm'
import { CutoverChoice, type Cutover } from './CutoverChoice'
import { shortDigest } from './engine'
import type { EngineActions } from './useEngineActions'

type Props = {
  engine: ComponentEngineView
  names: ReadonlyMap<string, string>
  cutover: Cutover
  onCutover: (value: Cutover) => void
  actions: EngineActions
  ask: Ask
}

export function EngineHistory({ engine, names, cutover, onCutover, actions, ask }: Props) {
  const t = useT()
  const format = useFormat()
  const activeNumber = engine.runtime?.active?.generation
  const revision = engine.runtime?.revision

  const rollback = (entry: ComponentHistoryView) => {
    if (revision === undefined) return
    const number = entry.generation
    ask({
      title: t('admin.engine.history.rollbackTitle', { number }),
      description: `${t('admin.engine.history.rollbackBody')}${cutover === 'revoke' ? ` ${t('admin.engine.cutover.revokeBody')}` : ''}`,
      confirmLabel: t('admin.engine.history.rollback'),
      run: () => actions.run('post', '/admin/plugins/components/rollback', { generation: number, expectedRevision: revision, cutover }),
    })
  }

  return (
    <Card title={t('admin.engine.history.title')} description={t('admin.engine.history.body')}>
      {engine.history.length === 0 ? <p className="text-sm text-muted-foreground">{t('admin.engine.history.empty')}</p> : null}
      {engine.history.length > 1 ? <CutoverChoice value={cutover} onChange={onCutover} /> : null}
      <ul className="divide-y divide-border">
        {engine.history.map((entry) => (
          <li key={entry.generation} className="flex flex-wrap items-center justify-between gap-2 py-2">
            <div className="min-w-0">
              <p className="flex flex-wrap items-center gap-2 text-sm font-medium">
                {t('admin.engine.history.generation', { number: entry.generation })}
                {entry.generation === activeNumber ? <StatusChip tone="success" label={t('admin.engine.state.active')} /> : null}
                <span className="font-normal text-muted-foreground">{format.dateTime(entry.createdAt)}</span>
              </p>
              {entry.rollbackOf === null ? null : <p className="text-xs text-muted-foreground">{t('admin.engine.history.rollbackOf', { number: entry.rollbackOf })}</p>}
              <p className="break-words text-xs text-muted-foreground">{entry.order.map((member) => `${names.get(member.plugin) ?? member.plugin} ${shortDigest(member.digest)}`).join(', ')}</p>
            </div>
            {entry.generation === activeNumber ? null : (
              <Button variant="outlined" compact disabled={actions.busy} aria-label={t('admin.engine.history.rollbackLabel', { number: entry.generation })} onClick={() => rollback(entry)}>
                {t('admin.engine.history.rollback')}
              </Button>
            )}
          </li>
        ))}
      </ul>
    </Card>
  )
}
