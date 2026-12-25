import { useState } from 'react'
import { Form, router } from '@inertiajs/react'
import type { OutgoingTestView, OutgoingServerView } from '@/types/api'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Page } from '@/ui/Page'
import type { FormFields } from '@/ui/FormDialog'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { SelectField, TextField } from '@/ui/Fields'
import { notify } from '@/ui/dom/snackbar'

const PORTS = [587, 465, 25] as const

const IN_PLACE = { preserveScroll: true, preserveState: true }

const text = (value: FormFields[string]) => String(value ?? '').trim()

const serverOf = ({ host, port, username, sender, password }: FormFields) => ({ host: text(host), port: Number(text(port)), username: text(username), sender: text(sender), password: text(password) || null })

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

function ServerForm({ server }: { server: OutgoingServerView | null }) {
  const t = useT()
  return (
    <Form<FormFields> action="/admin/sending" method="put" transform={serverOf} options={IN_PLACE} className="grid gap-3" onSuccess={() => notify(t('admin.sending.saved'))}>
      {({ errors, processing }) => (
        <>
          <div className="grid gap-3 sm:grid-cols-3">
            <div className="sm:col-span-2">
              <TextField name="host" required label={t('admin.sending.host')} helper={t('admin.sending.hostHint')} error={serverError(t, errors.host)} defaultValue={server?.host ?? ''} autoComplete="off" />
            </div>
            <SelectField name="port" label={t('admin.sending.port')} error={serverError(t, errors.port)} defaultValue={server?.port ?? PORTS[0]}>
              {PORTS.map((port) => (
                <option key={port} value={port}>
                  {t(`admin.sending.port${port}`)}
                </option>
              ))}
            </SelectField>
          </div>
          <TextField name="sender" type="email" required label={t('admin.sending.sender')} helper={t('admin.sending.senderHint')} error={serverError(t, errors.sender)} defaultValue={server?.sender ?? ''} autoComplete="off" />
          <div className="grid gap-3 sm:grid-cols-2">
            <TextField name="username" label={t('admin.sending.username')} error={serverError(t, errors.username)} defaultValue={server?.username ?? ''} autoComplete="off" />
            <TextField name="password" type="password" autoComplete="new-password" label={t('admin.sending.password')} helper={server?.hasPassword ? t('admin.sending.passwordKept') : undefined} error={serverError(t, errors.password)} />
          </div>
          <div className="flex justify-end">
            <Button type="submit" variant="filled" disabled={processing}>
              {t('admin.sending.save')}
            </Button>
          </div>
        </>
      )}
    </Form>
  )
}

function ServerTest() {
  const t = useT()
  const [result, setResult] = useState<OutgoingTestView | null>(null)
  return (
    <Form<FormFields>
      action="/admin/sending/test"
      method="post"
      transform={({ to }) => ({ to: text(to) })}
      options={IN_PLACE}
      className="grid gap-3 border-t border-border pt-3"
      onStart={() => setResult(null)}
      onFlash={({ sendingTest }) => setResult(sendingTest ?? null)}
    >
      {({ errors, processing }) => (
        <>
          <div className="flex flex-wrap items-end gap-3">
            <div className="min-w-64 flex-1">
              <TextField name="to" type="email" required label={t('admin.sending.testTo')} error={serverError(t, errors.to ?? errors.server)} />
            </div>
            <Button type="submit" disabled={processing}>
              {t('admin.sending.test')}
            </Button>
          </div>
          {result ? <TestResult result={result} /> : null}
        </>
      )}
    </Form>
  )
}

export function SendingView({ server }: { server: OutgoingServerView | null }) {
  const t = useT()
  const [isRemoving, setRemoving] = useState(false)
  const remove = () => {
    setRemoving(false)
    router.delete('/admin/sending', { preserveScroll: true, onSuccess: () => notify(t('admin.sending.removed')) })
  }
  const stored = server ? JSON.stringify(server) : 'none'
  return (
    <Page title={t('admin.sending.title')} lead={t('admin.sending.lead')}>
      <Card title={t('admin.sending.card')} description={server ? t('admin.sending.on', { host: server.host }) : t('admin.sending.off')} actions={server ? <Button onClick={() => setRemoving(true)}>{t('admin.sending.remove')}</Button> : null}>
        {isRemoving ? <InlineConfirm title={t('admin.sending.removeTitle')} description={t('admin.sending.removeBody')} confirmLabel={t('admin.sending.remove')} cancelLabel={t('common.cancel')} onConfirm={remove} onCancel={() => setRemoving(false)} /> : null}
        <ServerForm key={`form ${stored}`} server={server} />
        {server ? <ServerTest key={`test ${stored}`} /> : null}
      </Card>
    </Page>
  )
}
