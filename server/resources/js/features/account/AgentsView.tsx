import { useReducer, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import type { AgentAppInput, AgentAppOption, AgentCallView, AgentFolderOption, AgentTokenView, CreatedAgentToken } from '@/types/api'
import { httpApi } from '@/http/client'
import { useFormat, useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { CopyField } from '@/ui/CopyField'
import { Checkbox, TextField } from '@/ui/Fields'
import { AccountPage } from './AccountPage'
import { AgentApps } from './AgentApps'
import { AgentLists } from './AgentLists'

type Props = { tokens: AgentTokenView[]; calls: AgentCallView[]; folders: AgentFolderOption[]; apps: AgentAppOption[]; endpoint: string }

type State = { created: CreatedAgentToken | null; error: string | null; chosen: number[]; write: boolean; used: AgentAppInput[] }
const initial: State = { created: null, error: null, chosen: [], write: false, used: [] }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

export function AgentsView({ tokens, calls, folders, apps, endpoint }: Props) {
  const t = useT()
  const format = useFormat()
  const [state, patch] = useReducer(merge, initial)
  const { created, error, chosen, write, used } = state
  const toggle = (id: number) => patch({ chosen: chosen.includes(id) ? chosen.filter((other) => other !== id) : [...chosen, id] })

  function create(event: FormEvent<HTMLFormElement>): void {
    event.preventDefault()
    const form = event.currentTarget
    const data = new FormData(form)
    httpApi
      .createAgentToken({ name: String(data.get('name') ?? '').trim(), write, folderIds: chosen, apps: used.map((app) => ({ ...app, mayWrite: write && app.mayWrite })), days: Number(data.get('days') ?? 30) })
      .then(
        (result) => {
          patch({ created: result, error: null, chosen: [], write: false, used: [] })
          form.reset()
          router.reload({ only: ['tokens'] })
        },
        (failure) => patch({ error: failureText(t, failure) }),
      )
  }

  return (
    <AccountPage title={t('account.agents.title')} tab={t('account.nav.agents')} lead={t('account.agents.lead')}>
      <Card title={t('account.agents.create')} description={t('account.agents.createBody')}>
        <form onSubmit={create} className="grid max-w-md gap-3">
          <TextField name="name" label={t('account.agents.name')} required helper={t('account.agents.nameHint')} />
          <fieldset className="grid gap-1">
            <legend className="text-xs font-medium text-muted-foreground">{t('account.agents.folders')}</legend>
            {folders.map((folder) => (
              <Checkbox key={folder.id} label={folder.name} checked={chosen.includes(folder.id)} onChange={() => toggle(folder.id)} />
            ))}
          </fieldset>
          <div className="flex flex-wrap gap-4">
            <Checkbox disabled defaultChecked label={t('account.agents.read')} />
            <Checkbox checked={write} onChange={() => patch({ write: !write })} label={t('account.agents.write')} />
          </div>
          <AgentApps apps={apps} chosen={used} canWrite={write} onChange={(next) => patch({ used: next })} />
          <TextField name="days" type="number" label={t('account.agents.days')} defaultValue={30} />
          {error ? <Callout tone="warning">{error}</Callout> : null}
          <div>
            <Button type="submit" variant="filled">
              {t('account.agents.create')}
            </Button>
          </div>
        </form>
        {created ? (
          <Callout title={t('account.agents.secretTitle', { name: created.token.name })} action={<Button compact onClick={() => patch({ created: null })}>{t('common.close')}</Button>}>
            <p className="mb-2">{t('account.agents.secretBody', { date: format.date(created.token.expiresAt) })}</p>
            <CopyField label={t('account.agents.secret')} value={created.secret} copyLabel={t('common.copy')} copiedLabel={t('common.copied')} failedLabel={t('error.generic')} />
          </Callout>
        ) : null}
      </Card>
      <AgentLists tokens={tokens} calls={calls} />
      <p className="text-sm text-muted-foreground">{t('account.agents.endpoint', { url: endpoint })}</p>
    </AccountPage>
  )
}
