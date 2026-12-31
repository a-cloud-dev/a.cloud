import { router, useForm } from '@inertiajs/react'
import { useState, type FormEvent } from 'react'
import type { AdminSecretView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { SelectField, TextField } from '@/ui/Fields'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Section } from '@/ui/Section'
import { StatusChip } from '@/ui/kit/StatusChip'

type Props = { id: string; secrets: readonly AdminSecretView[]; hosts: readonly string[]; readOnly?: boolean }

type KeyProps = { id: string; secret: AdminSecretView; hosts: readonly string[] }

function addressOf(id: string): string {
  return `/admin/plugins/${encodeURIComponent(id)}/component-secrets`
}

function KeyForm({ id, secret, hosts }: KeyProps) {
  const t = useT()
  const { data, setData, put, processing, errors, reset } = useForm({ name: secret.name, value: '', host: secret.isSigning ? '' : secret.sentTo || hosts[0] || '' })
  const save = (event: FormEvent) => {
    event.preventDefault()
    put(addressOf(id), { preserveScroll: true, onSuccess: () => reset('value') })
  }
  return (
    <form onSubmit={save} className="grid gap-3">
      <TextField type="password" autoComplete="new-password" label={t(secret.sentTo ? 'store.keys.replace' : 'store.keys.value')} value={data.value} error={errors.value} onChange={(event) => setData('value', event.target.value)} />
      {hosts.length > 1 && !secret.isSigning ? (
        <SelectField label={t('store.keys.address')} value={data.host} onChange={(event) => setData('host', event.target.value)}>
          {hosts.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </SelectField>
      ) : null}
      <p className="text-sm text-muted-foreground">{secret.isSigning ? t('store.keys.signingOnly') : t('store.keys.sentOnly', { address: data.host })}</p>
      <div>
        <Button type="submit" variant="filled" aria-label={`${t('store.keys.save')}: ${secret.label}`} disabled={processing || data.value === ''}>
          {t('store.keys.save')}
        </Button>
      </div>
    </form>
  )
}

function KeyRemoval({ id, secret }: { id: string; secret: AdminSecretView }) {
  const t = useT()
  const [asking, setAsking] = useState(false)
  const remove = () => router.put(addressOf(id), { name: secret.name, value: null, host: null }, { preserveScroll: true, onFinish: () => setAsking(false) })
  return asking ? (
    <InlineConfirm title={t('store.keys.removeTitle', { name: secret.label })} description={t('store.keys.removeHint')} confirmLabel={t('store.keys.remove')} onConfirm={remove} onCancel={() => setAsking(false)} />
  ) : (
    <Button variant="text" aria-label={`${t('store.keys.remove')}: ${secret.label}`} onClick={() => setAsking(true)}>
      {t('store.keys.remove')}
    </Button>
  )
}

function Key({ id, secret, hosts, readOnly }: KeyProps & { readOnly: boolean }) {
  const t = useT()
  const set = secret.isSigning ? secret.sentTo === '' : Boolean(secret.sentTo)
  const state = <StatusChip label={t(set ? 'store.keys.set' : 'store.keys.unset')} tone={set ? 'success' : 'neutral'} />
  if (readOnly)
    return (
      <Section framed title={secret.label} actions={state}>
        {null}
      </Section>
    )
  return (
    <Section framed title={secret.label} actions={state}>
      {secret.isSigning || hosts.length > 0 ? <KeyForm id={id} secret={secret} hosts={hosts} /> : <p className="text-sm text-muted-foreground">{t('store.keys.noAddress')}</p>}
      {set ? (
        <div>
          <KeyRemoval id={id} secret={secret} />
        </div>
      ) : null}
    </Section>
  )
}

export function AppKeys({ id, secrets, hosts, readOnly = false }: Props) {
  const t = useT()
  return (
    <div className="grid gap-4">
      <p className="text-sm text-muted-foreground">{t('store.keys.intro')}</p>
      {secrets.map((secret) => (
        <Key key={secret.name} id={id} secret={secret} hosts={hosts} readOnly={readOnly} />
      ))}
    </div>
  )
}
