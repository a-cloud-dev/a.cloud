import { useState, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import type { MailRelayTestView, MailRelayView } from '@/types/api'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { SelectField, TextField } from '@/ui/Fields'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { relayApi } from './relayApi'

const PORTS = [587, 465, 25] as const

type Status = { kind: 'idle' } | { kind: 'busy' } | { kind: 'tested'; result: MailRelayTestView } | { kind: 'removing' }

const text = (form: FormData, name: string) => String(form.get(name) ?? '').trim()

function TestResult({ result }: { result: MailRelayTestView }) {
  const t = useT()
  if (!result.ok) {
    return (
      <Callout tone="warning" title={t('admin.mail.relay.testFailed')}>
        {result.message}
      </Callout>
    )
  }
  return <Callout title={t('admin.mail.relay.testPassed')}>{result.queued ? t('admin.mail.relay.testQueued') : result.message || t('admin.mail.relay.testSignedIn')}</Callout>
}

function RelayForm({ relay, busy, onSave }: { relay: MailRelayView | null; busy: boolean; onSave: (form: FormData) => void }) {
  const t = useT()
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    onSave(new FormData(event.currentTarget))
  }
  return (
    <form className="grid gap-3" onSubmit={submit}>
      <div className="grid gap-3 sm:grid-cols-3">
        <div className="sm:col-span-2">
          <TextField name="host" required label={t('admin.mail.relay.host')} helper={t('admin.mail.relay.hostHint')} defaultValue={relay?.host ?? ''} autoComplete="off" />
        </div>
        <SelectField name="port" label={t('admin.mail.relay.port')} defaultValue={relay?.port ?? PORTS[0]}>
          {PORTS.map((port) => (
            <option key={port} value={port}>
              {t(`admin.mail.relay.port${port}`)}
            </option>
          ))}
        </SelectField>
      </div>
      <div className="grid gap-3 sm:grid-cols-2">
        <TextField name="username" label={t('admin.mail.relay.username')} defaultValue={relay?.username ?? ''} autoComplete="off" />
        <TextField name="password" type="password" autoComplete="new-password" label={t('admin.mail.relay.password')} helper={relay?.hasPassword ? t('admin.mail.relay.passwordKept') : undefined} />
      </div>
      <div className="flex justify-end">
        <Button type="submit" variant="filled" disabled={busy}>
          {t('admin.mail.relay.save')}
        </Button>
      </div>
    </form>
  )
}

function RelayTest({ busy, result, onTest }: { busy: boolean; result: MailRelayTestView | null; onTest: (to: string) => void }) {
  const t = useT()
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    onTest(text(new FormData(event.currentTarget), 'to'))
  }
  return (
    <form className="grid gap-3 border-t border-border pt-3" onSubmit={submit}>
      <div className="flex flex-wrap items-end gap-3">
        <div className="min-w-64 flex-1">
          <TextField name="to" type="email" label={t('admin.mail.relay.testTo')} helper={t('admin.mail.relay.testHint')} />
        </div>
        <Button type="submit" disabled={busy}>
          {t('admin.mail.relay.test')}
        </Button>
      </div>
      {result ? <TestResult result={result} /> : null}
    </form>
  )
}

export function RelayCard({ relay }: { relay: MailRelayView | null }) {
  const t = useT()
  const [status, setStatus] = useState<Status>({ kind: 'idle' })
  const busy = status.kind === 'busy'
  async function run(task: () => Promise<Status>): Promise<void> {
    setStatus({ kind: 'busy' })
    try {
      setStatus(await task())
    } catch (failure) {
      notifyError(failureText(t, failure))
      setStatus({ kind: 'idle' })
    }
  }
  const save = (form: FormData) =>
    run(async () => {
      const password = text(form, 'password')
      await relayApi.save({ host: text(form, 'host'), port: Number(text(form, 'port')), username: text(form, 'username'), password: password === '' ? null : password })
      router.reload({ only: ['relay'] })
      notify(t('admin.mail.relay.saved'))
      return { kind: 'idle' }
    })
  const remove = () =>
    run(async () => {
      await relayApi.remove()
      router.reload({ only: ['relay'] })
      notify(t('admin.mail.relay.removed'))
      return { kind: 'idle' }
    })
  const actions = relay ? (
    <Button disabled={busy} onClick={() => setStatus({ kind: 'removing' })}>
      {t('admin.mail.relay.remove')}
    </Button>
  ) : null
  return (
    <Card title={t('admin.mail.relay.title')} description={relay ? t('admin.mail.relay.active', { host: relay.host }) : t('admin.mail.relay.direct')} actions={actions}>
      {status.kind === 'removing' ? (
        <InlineConfirm
          title={t('admin.mail.relay.removeTitle')}
          description={t('admin.mail.relay.removeBody')}
          confirmLabel={t('admin.mail.relay.remove')}
          cancelLabel={t('common.cancel')}
          onConfirm={() => void remove()}
          onCancel={() => setStatus({ kind: 'idle' })}
        />
      ) : null}
      <p className="text-sm text-muted-foreground">{t('admin.mail.relay.lead')}</p>
      <RelayForm key={relay ? `${relay.host}:${relay.port}:${relay.username}:${relay.hasPassword}` : 'none'} relay={relay} busy={busy} onSave={(form) => void save(form)} />
      {relay ? <RelayTest busy={busy} result={status.kind === 'tested' ? status.result : null} onTest={(to) => void run(async () => ({ kind: 'tested', result: await relayApi.test(to) }))} /> : null}
    </Card>
  )
}
