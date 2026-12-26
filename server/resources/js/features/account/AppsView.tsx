import { useReducer, useState } from 'react'
import { router } from '@inertiajs/react'
import type { AppPasswordTarget, AppTokenView } from '@/types/api'
import { httpApi } from '@/http/client'
import { useFormat, useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button, IconButton } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { CopyField } from '@/ui/CopyField'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { FieldRow } from '@/ui/FieldRow'
import { SelectField, TextField } from '@/ui/Fields'
import { Item, List } from '@/ui/List'
import { notify } from '@/ui/dom/snackbar'
import { closes } from '@/ui/closes'
import { AccountPage } from './AccountPage'
import { appsReducer, initialApps } from './appsState'
import { KeyRoundIcon, Trash2Icon } from 'lucide-react'

export function AppsView({ tokens, apps, chosen }: { tokens: AppTokenView[]; apps: AppPasswordTarget[]; chosen: string | null }) {
  const t = useT()
  const format = useFormat()
  const [revoking, setRevoking] = useState<AppTokenView | null>(null)
  const [state, dispatch] = useReducer(appsReducer, { ...initialApps, app: chosen ?? '' })
  const create = () => {
    if (state.creating || state.name.trim() === '') return
    dispatch({ type: 'submit' })
    httpApi.createToken({ name: state.name.trim(), app: state.app || null }).then(
      (created) => {
        dispatch({ type: 'created', token: created })
        router.reload({ only: ['tokens'] })
      },
      (failure) => dispatch({ type: 'failed', message: failureText(t, failure) }),
    )
  }
  return (
    <AccountPage title={t('account.apps.title')} lead={t('account.apps.lead')}>
      <Card title={t('account.apps.new')} description={t('account.apps.newBody')}>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            create()
          }}
        >
          {apps.length > 0 ? (
            <div className="mb-3 max-w-md">
              <SelectField label={t('account.apps.for')} value={state.app} onChange={(event) => dispatch({ type: 'app', value: event.target.value })}>
                <option value="">{t('account.apps.forSync')}</option>
                {apps.map((app) => (
                  <option key={app.id} value={app.id}>
                    {app.name}
                  </option>
                ))}
              </SelectField>
              <p className="mt-1 text-xs text-muted-foreground">{t(state.app ? 'account.apps.forAppHint' : 'account.apps.forSyncHint')}</p>
            </div>
          ) : null}
          <FieldRow action={<Button type="submit" variant="filled" disabled={state.creating || state.name.trim() === ''}>
            {t('account.apps.create')}
          </Button>}>
<TextField label={t('account.apps.name')} value={state.name} onChange={(event) => dispatch({ type: 'name', value: event.target.value })} error={state.error} helper={t('account.apps.nameHint')} />
</FieldRow>
        </form>
        {state.created ? (
          <Callout title={t('account.apps.secret.title')} action={<Button compact onClick={() => dispatch({ type: 'dismiss' })}>{t('share.done')}</Button>}>
            <p className="mb-2">{t('account.apps.secret.body')}</p>
            <CopyField label={t('account.apps.secret.title')} value={state.created.secret} copyLabel={t('common.copy')} copiedLabel={t('account.apps.secret.copied')} failedLabel={t('error.generic')} />
          </Callout>
        ) : null}
      </Card>
      <Card title={t('account.apps.connected')} description={t('account.apps.connectedBody')}>
        {tokens.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t('account.apps.empty.body')}</p>
        ) : (
          <List plain label={t('account.apps.connected')}>
            {tokens.map((token) => (
              <Item
                key={token.id}
                icon={KeyRoundIcon}
                title={token.name}
                description={`${token.app ? `${t('account.apps.onlyFor', { app: token.app.name })} · ` : ''}${t('account.apps.created', { date: format.date(token.createdAt) })} · ${token.lastUsedAt ? (token.lastIp ? t('account.apps.lastUsedFrom', { date: format.dateTime(token.lastUsedAt), ip: token.lastIp }) : t('account.apps.lastUsed', { date: format.dateTime(token.lastUsedAt) })) : t('account.apps.neverUsed')}`}
                actions={
                  <IconButton
                    icon={Trash2Icon}
                    label={t('account.apps.revoke', { name: token.name })}
                    onClick={() => setRevoking(token)}
                  />
                }
                below={
                  revoking?.id === token.id ? (
                    <InlineConfirm
                      title={t('account.apps.confirm.title', { name: token.name })}
                      description={t('account.apps.confirm.body')}
                      confirmLabel={t('account.apps.confirm.action')}
                      cancelLabel={t('common.cancel')}
                      onCancel={() => setRevoking(null)}
                      onConfirm={() => router.delete(`/account/apps/${token.id}`, { preserveScroll: true, only: ['tokens'], onSuccess: () => notify(t('account.apps.revoked')), onFinish: () => setRevoking(closes(revoking)) })}
                    />
                  ) : null
                }
              />
            ))}
          </List>
        )}
      </Card>
    </AccountPage>
  )
}
