import { useState, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import type { OutgoingTestView, OutgoingServerView } from '@/types/api'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Page } from '@/ui/Page'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { SelectField, TextField } from '@/ui/Fields'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { sendingApi } from './sendingApi'

const PORTS = [587, 465, 25] as const

type Status = { kind: 'idle' } | { kind: 'busy' } | { kind: 'tested'; result: OutgoingTestView } | { kind: 'removing' }

const text = (form: FormData, name: string) => String(form.get(name) ?? '').trim()

function TestResult({ result }: { result: OutgoingTestView }) {
  const t = useT()
  if (!result.ok) {
    return (
      <Callout tone="warning" title={t('admin.sending.testFailed')}>
        {result.message}
      </Callout>
    )
  }
  return <Callout tone="success">{t('admin.sending.testPassed')}</Callout>
}

function ServerForm({ server, busy, onSave }: { server: OutgoingServerView | null; busy: boolean; onSave: (form: FormData) => void }) {
  const t = useT()
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    onSave(new FormData(event.currentTarget))
  }
  return (
    <form className="grid gap-3" onSubmit={submit}>
      <div className="grid gap-3 sm:grid-cols-3">
        <div className="sm:col-span-2">
          <TextField name="host" required label={t('admin.sending.host')} helper={t('admin.sending.hostHint')} defaultValue={server?.host ?? ''} autoComplete="off" />
        </div>
        <SelectField name="port" label={t('admin.sending.port')} defaultValue={server?.port ?? PORTS[0]}>
          {PORTS.map((port) => (
            <option key={port} value={port}>
              {t(`admin.sending.port${port}`)}
            </option>
          ))}
        </SelectField>
      </div>
      <TextField name="sender" type="email" required label={t('admin.sending.sender')} helper={t('admin.sending.senderHint')} defaultValue={server?.sender ?? ''} autoComplete="off" />
      <div className="grid gap-3 sm:grid-cols-2">
        <TextField name="username" label={t('admin.sending.username')} defaultValue={server?.username ?? ''} autoComplete="off" />
        <TextField name="password" type="password" autoComplete="new-password" label={t('admin.sending.password')} helper={server?.hasPassword ? t('admin.sending.passwordKept') : undefined} />
      </div>
      <div className="flex justify-end">
        <Button type="submit" variant="filled" disabled={busy}>
          {t('admin.sending.save')}
        </Button>
      </div>
    </form>
  )
}

function ServerTest({ busy, result, onTest }: { busy: boolean; result: OutgoingTestView | null; onTest: (to: string) => void }) {
  const t = useT()
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    onTest(text(new FormData(event.currentTarget), 'to'))
  }
  return (
    <form className="grid gap-3 border-t border-border pt-3" onSubmit={submit}>
      <div className="flex flex-wrap items-end gap-3">
        <div className="min-w-64 flex-1">
          <TextField name="to" type="email" required label={t('admin.sending.testTo')} />
        </div>
        <Button type="submit" disabled={busy}>
          {t('admin.sending.test')}
        </Button>
      </div>
      {result ? <TestResult result={result} /> : null}
    </form>
  )
}

export function SendingView({ server }: { server: OutgoingServerView | null }) {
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
      await sendingApi.save({ host: text(form, 'host'), port: Number(text(form, 'port')), username: text(form, 'username'), sender: text(form, 'sender'), password: password === '' ? null : password })
      router.reload({ only: ['server'] })
      notify(t('admin.sending.saved'))
      return { kind: 'idle' }
    })
  const remove = () =>
    run(async () => {
      await sendingApi.remove()
      router.reload({ only: ['server'] })
      notify(t('admin.sending.removed'))
      return { kind: 'idle' }
    })
  const actions = server ? (
    <Button disabled={busy} onClick={() => setStatus({ kind: 'removing' })}>
      {t('admin.sending.remove')}
    </Button>
  ) : null
  return (
    <Page title={t('admin.sending.title')} lead={t('admin.sending.lead')}>
    <Card title={t('admin.sending.card')} description={server ? t('admin.sending.on', { host: server.host }) : t('admin.sending.off')} actions={actions}>
      {status.kind === 'removing' ? (
        <InlineConfirm
          title={t('admin.sending.removeTitle')}
          description={t('admin.sending.removeBody')}
          confirmLabel={t('admin.sending.remove')}
          cancelLabel={t('common.cancel')}
          onConfirm={() => void remove()}
          onCancel={() => setStatus({ kind: 'idle' })}
        />
      ) : null}
      <ServerForm key={server ? JSON.stringify(server) : 'none'} server={server} busy={busy} onSave={(form) => void save(form)} />
      {server ? <ServerTest busy={busy} result={status.kind === 'tested' ? status.result : null} onTest={(to) => void run(async () => ({ kind: 'tested', result: await sendingApi.test(to) }))} /> : null}
    </Card>
    </Page>
  )
}
