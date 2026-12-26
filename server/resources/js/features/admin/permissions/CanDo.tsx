import { useState } from 'react'
import { httpApi } from '@/http/client'
import { useRequest } from '@/http/useRequest'
import { useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Tag } from '@/ui/kit'
import type { IamAccessCheckView } from '@/types/api'
import { DecisionSteps, VerdictChip } from './DecisionSteps'
import { parseKey, type Data } from './model'
import { ActionPick, PersonPick, ResourcePick, firstResource } from './pickers'

type Choice = { person: string; action: string; resource: string }

export function CanDo({ data, onRule }: { data: Data; onRule: (id: number) => void }) {
  const t = useT()
  const [choice, setChoice] = useState<Choice>({ person: '', action: '', resource: '' })
  const { result, error, busy, run, reset } = useRequest<IamAccessCheckView>()
  function pick(patch: Partial<Choice>): void {
    const next = { ...choice, ...patch }
    if (patch.action !== undefined) next.resource = firstResource(data, patch.action)
    setChoice(next)
    const resource = parseKey(next.resource)
    if (!next.person || !next.action || !resource) return reset()
    void run(() => httpApi.checkAccess({ userId: Number(next.person), action: next.action, resource }))
  }
  return (
    <Card title={t('admin.permissions.can.title')} description={t('admin.permissions.can.body')}>
      <div className="grid gap-3 md:grid-cols-3">
        <PersonPick people={data.people} label={t('admin.permissions.pick.person')} value={choice.person} onChange={(person) => pick({ person })} />
        <ActionPick data={data} label={t('admin.permissions.pick.action')} value={choice.action} onChange={(action) => pick({ action })} />
        {choice.action ? <ResourcePick data={data} action={choice.action} label={t('admin.permissions.pick.resource')} value={choice.resource} onChange={(resource) => pick({ resource })} /> : null}
      </div>
      {busy ? <p className="text-sm text-muted-foreground">{t('admin.permissions.busy')}</p> : null}
      {error ? <Callout tone="warning">{error}</Callout> : null}
      {result ? (
        <div className="grid gap-3 border-t border-border pt-3" aria-live="polite">
          <p className="flex flex-wrap items-center gap-2">
            <VerdictChip decision={result.decision} />
            <Tag>{result.decision.role ? t('admin.permissions.result.role', { role: result.decision.role }) : t('admin.permissions.result.noRole')}</Tag>
            <span className="text-sm">{result.user.displayName}</span>
            <span className="text-sm text-muted-foreground">· {result.resourceLabel}</span>
          </p>
          <p className="text-base">{result.decision.summary}</p>
          <DecisionSteps decision={result.decision} data={data} onRule={onRule} />
        </div>
      ) : null}
    </Card>
  )
}
