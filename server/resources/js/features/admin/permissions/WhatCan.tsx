import { useState } from 'react'
import { httpApi } from '@/http/client'
import { useRequest } from '@/http/useRequest'
import { useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Tag } from '@/ui/kit'
import type { IamWhatCanView } from '@/types/api'
import type { Data } from './model'
import { PersonPick } from './pickers'
import { actionSummary } from './catalogueText'

export function WhatCan({ data }: { data: Data }) {
  const t = useT()
  const [person, setPerson] = useState('')
  const { result, error, busy, run, reset } = useRequest<IamWhatCanView>()
  const summary = (id: string) => actionSummary(t, id, data.catalogue.actions.find((action) => action.id === id)?.summary ?? id)
  function pick(value: string): void {
    setPerson(value)
    if (!value) return reset()
    void run(() => httpApi.accessOf(Number(value)))
  }
  return (
    <Card title={t('admin.permissions.what.title')} description={t('admin.permissions.what.body')}>
      <div className="max-w-100">
        <PersonPick people={data.people} label={t('admin.permissions.pick.person')} value={person} onChange={pick} />
      </div>
      {busy ? <p className="text-sm text-muted-foreground">{t('admin.permissions.busy')}</p> : null}
      {error ? <Callout tone="warning">{error}</Callout> : null}
      {result ? (
        <ul className="m-0 grid list-none divide-y divide-border border-t border-border p-0" aria-live="polite">
          {result.holdings.length === 0 ? <li className="py-3 text-sm text-muted-foreground">{t('admin.permissions.what.none')}</li> : null}
          {result.holdings.map((holding) => (
            <li key={`${holding.resource.kind}:${holding.resource.id}`} className="grid gap-2 py-3">
              <p className="flex items-center gap-2">
                <span className="text-base font-medium">{holding.label}</span>
                <Tag>{holding.role}</Tag>
              </p>
              <div className="flex flex-wrap items-center gap-1">
                <span className="mr-1 text-xs text-muted-foreground">{t('admin.permissions.what.allowed')}</span>
                {holding.allowed.map((id) => (
                  <Tag key={id} signal="green">
                    {summary(id)}
                  </Tag>
                ))}
              </div>
              {holding.denied.length > 0 ? (
                <div className="flex flex-wrap items-center gap-1">
                  <span className="mr-1 text-xs text-muted-foreground">{t('admin.permissions.what.denied')}</span>
                  {holding.denied.map((id) => (
                    <Tag key={id} signal="red">
                      {summary(id)}
                    </Tag>
                  ))}
                </div>
              ) : null}
            </li>
          ))}
        </ul>
      ) : null}
    </Card>
  )
}
