import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AppPasswordTarget, AppTokenView, CreatedAppToken } from '@/types/api'
import { httpApi } from '@/http/client'
import { useRequest } from '@/http/useRequest'
import { useFormat, useT } from '@/i18n'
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
import { PhoneCard } from './PhoneCard'
import { KeyRoundIcon, Trash2Icon } from 'lucide-react'

type Props = { tokens: AppTokenView[]; apps: AppPasswordTarget[]; chosen: string | null; address: string }

export function AppsView({ tokens, apps, chosen, address }: Props) {
  const t = useT()
  const format = useFormat()
  const [revoking, setRevoking] = useState<AppTokenView | null>(null)
  const [name, setName] = useState('')
  const [picked, setPicked] = useState<string | null>(null)
  const [created, setCreated] = useState<CreatedAppToken | null>(null)
  const { error, busy, run, reset } = useRequest()
  const app = picked ?? chosen ?? ''
  const create = () => {
    if (busy || name.trim() === '') return
    void run(async () => {
      setCreated(await httpApi.createToken({ name: name.trim(), app: app || null }))
      setName('')
      router.reload({ only: ['tokens'] })
    })
  }
  const typed = () => (error ? reset() : undefined)
  return (
    <AccountPage title={t('account.apps.title')} lead={t('account.apps.lead')}>
      <PhoneCard address={address} />
      <Card title={t('account.apps.new')} description={t('account.apps.newBody')}>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            create()
          }}
        >
          {apps.length > 0 ? (
            <div className="mb-3 max-w-md">
              <SelectField label={t('account.apps.for')} value={app} onChange={(event) => { setPicked(event.target.value); typed() }}>
                <option value="">{t('account.apps.forSync')}</option>
                {apps.map((one) => (
                  <option key={one.id} value={one.id}>
                    {one.name}
                  </option>
                ))}
              </SelectField>
              <p className="mt-1 text-xs text-muted-foreground">{t(app ? 'account.apps.forAppHint' : 'account.apps.forSyncHint')}</p>
            </div>
          ) : null}
          <FieldRow action={<Button type="submit" variant="outlined" disabled={busy || name.trim() === ''}>
            {t('account.apps.create')}
          </Button>}>
<TextField label={t('account.apps.name')} value={name} onChange={(event) => { setName(event.target.value); typed() }} error={error} helper={t('account.apps.nameHint')} />
</FieldRow>
        </form>
        {created ? (
          <Callout title={t('account.apps.secret.title')} action={<Button compact onClick={() => setCreated(null)}>{t('share.done')}</Button>}>
            <p className="mb-2">{t('account.apps.secret.body')}</p>
            <CopyField label={t('account.apps.secret.title')} value={created.secret} copiedLabel={t('account.apps.secret.copied')} />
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
