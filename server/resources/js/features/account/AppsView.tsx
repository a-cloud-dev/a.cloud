import { useReducer, useState } from 'react'
import { router } from '@inertiajs/react'
import type { AppTokenView } from '@/types/api'
import { httpApi } from '@/http/client'
import { useFormat, useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button, IconButton } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { CopyField } from '@/ui/CopyField'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { FieldRow } from '@/ui/FieldRow'
import { TextField } from '@/ui/Fields'
import { Item, List } from '@/ui/List'
import { notify } from '@/ui/dom/snackbar'
import { closes } from '@/ui/closes'
import { AccountPage } from './AccountPage'
import { appsReducer, initialApps } from './appsState'
import { KeyRoundIcon, Trash2Icon } from 'lucide-react'

export function AppsView({ tokens }: { tokens: AppTokenView[] }) {
  const t = useT()
  const format = useFormat()
  const [revoking, setRevoking] = useState<AppTokenView | null>(null)
  const [state, dispatch] = useReducer(appsReducer, initialApps)
  const create = () => {
    if (state.creating || state.name.trim() === '') return
    dispatch({ type: 'submit' })
    httpApi.createToken({ name: state.name.trim() }).then(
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
                description={`${t('account.apps.created', { date: format.date(token.createdAt) })} · ${token.lastUsedAt ? (token.lastIp ? t('account.apps.lastUsedFrom', { date: format.dateTime(token.lastUsedAt), ip: token.lastIp }) : t('account.apps.lastUsed', { date: format.dateTime(token.lastUsedAt) })) : t('account.apps.neverUsed')}`}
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
