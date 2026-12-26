import { useState } from 'react'
import { httpApi } from '@/http/client'
import { useRequest } from '@/http/useRequest'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Tag } from '@/ui/kit'
import type { IamWhoCanEntry } from '@/types/api'
import { DecisionSteps, VerdictChip } from './DecisionSteps'
import { parseKey, type Data } from './model'
import { ActionPick, ResourcePick, firstResource } from './pickers'

type Choice = { action: string; resource: string }

export function WhoCan({ data, onRule }: { data: Data; onRule: (id: number) => void }) {
  const t = useT()
  const [choice, setChoice] = useState<Choice>({ action: '', resource: '' })
  const [open, setOpen] = useState<number | null>(null)
  const { result, error, busy, run, reset } = useRequest<IamWhoCanEntry[]>()
  function pick(patch: Partial<Choice>): void {
    const next = { ...choice, ...patch }
    if (patch.action !== undefined) next.resource = firstResource(data, patch.action)
    setChoice(next)
    setOpen(null)
    const resource = parseKey(next.resource)
    if (!next.action || !resource) return reset()
    void run(() => httpApi.whoCan({ action: next.action, resource }))
  }
  return (
    <Card title={t('admin.permissions.who.title')} description={t('admin.permissions.who.body')}>
      <div className="grid gap-3 md:grid-cols-2">
        <ActionPick data={data} label={t('admin.permissions.pick.action')} value={choice.action} onChange={(action) => pick({ action })} />
        {choice.action ? <ResourcePick data={data} action={choice.action} label={t('admin.permissions.pick.resource')} value={choice.resource} onChange={(resource) => pick({ resource })} /> : null}
      </div>
      {busy ? <p className="text-sm text-muted-foreground">{t('admin.permissions.busy')}</p> : null}
      {error ? <Callout tone="warning">{error}</Callout> : null}
      {result ? (
        <div className="grid gap-1 border-t border-border pt-3" aria-live="polite">
          <p className="text-sm text-muted-foreground">{result.length === 0 ? t('admin.permissions.who.none') : `${t.plural('admin.permissions.who.count', result.length)} · ${t('admin.permissions.who.capped')}`}</p>
          <ul className="m-0 grid list-none divide-y divide-border p-0">
            {result.map((entry) => (
              <li key={entry.user.id} className="grid gap-2 py-1">
                <div className="flex min-h-row items-center gap-3">
                  <span className="min-w-0 flex-1 truncate text-base">
                    {entry.user.displayName} <span className="text-sm text-muted-foreground">{entry.user.username}</span>
                  </span>
                  {entry.decision.role ? <Tag>{entry.decision.role}</Tag> : null}
                  <VerdictChip decision={entry.decision} />
                  <Button variant="quiet" compact onClick={() => setOpen(open === entry.user.id ? null : entry.user.id)}>
                    {t(open === entry.user.id ? 'admin.permissions.who.hide' : 'admin.permissions.who.why')}
                  </Button>
                </div>
                {open === entry.user.id ? (
                  <div className="pb-2 pl-1">
                    <DecisionSteps decision={entry.decision} data={data} onRule={onRule} />
                  </div>
                ) : null}
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </Card>
  )
}
