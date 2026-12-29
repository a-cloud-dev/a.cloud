import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { SecurityOverview } from '@/types/api'
import { identityApi } from '@/http/identity'
import { useRequest } from '@/http/useRequest'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { FieldRow } from '@/ui/FieldRow'
import { TextField } from '@/ui/Fields'
import { Item, List } from '@/ui/List'
import { createPasskey } from '@/ui/dom/passkey'
import { KeyRoundIcon, Trash2Icon } from 'lucide-react'

export function PasskeysCard({ security }: { security: SecurityOverview }) {
  const t = useT()
  const [name, setName] = useState('')
  const [isRefused, setRefused] = useState(false)
  const { error, run } = useRequest()
  const add = () =>
    run(async () => {
      setRefused(false)
      const credential = await createPasskey(await identityApi.registrationOptions())
      router.post('/account/security/passkeys', { name, credential }, { preserveScroll: true, onSuccess: () => setName(''), onError: () => setRefused(true) })
    })
  return (
    <Card title={t('passkeys.title')} description={t('passkeys.body')}>
      {security.passkeys.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t('passkeys.none')}</p>
      ) : (
        <List plain label={t('passkeys.title')}>
          {security.passkeys.map((passkey) => (
            <Item
              key={passkey.id}
              icon={KeyRoundIcon}
              title={passkey.name}
              actions={<IconButton icon={Trash2Icon} label={`${t('passkeys.remove')} ${passkey.name}`} onClick={() => router.delete(`/account/security/passkeys/${passkey.id}`, { preserveScroll: true })} />}
            />
          ))}
        </List>
      )}
      <FieldRow
        action={
          <Button variant="tonal" onClick={() => void add()}>
            {t('passkeys.add')}
          </Button>
        }
      >
        <TextField label={t('passkeys.name')} value={name} onChange={(event) => setName(event.target.value)} error={error || isRefused ? t('passkeys.failed') : null} />
      </FieldRow>
    </Card>
  )
}
