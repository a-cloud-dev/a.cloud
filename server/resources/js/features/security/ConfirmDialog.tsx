import { useReducer } from 'react'
import { HttpFailure } from '@/http/client'
import { identityApi } from '@/http/identity'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog } from '@/ui/Dialog'
import { TextField } from '@/ui/Fields'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { getPasskey } from '@/ui/dom/passkey'
import { cancelConfirmation, finishConfirmation } from '@/http/confirmation'

type Method = 'password' | 'code' | 'passkey'
type State = { method: Method; secret: string; error: string | null; busy: boolean }
const initial: State = { method: 'password', secret: '', error: null, busy: false }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

export default function ConfirmBody() {
  const t = useT()
  const [state, patch] = useReducer(merge, initial)
  const { method, secret, error, busy } = state
  const fail = (cause: unknown) => patch({ busy: false, error: cause instanceof HttpFailure ? failureText(t, cause) : t('confirm.failed') })
  const submit = () => {
    patch({ busy: true, error: null })
    identityApi.confirm({ currentPassword: method === 'password' ? secret : null, code: method === 'code' ? secret : null }).then(() => finishConfirmation(), fail)
  }
  const withPasskey = async () => {
    patch({ busy: true, error: null })
    try {
      const credential = await getPasskey(await identityApi.confirmPasskeyOptions())
      await identityApi.confirmPasskey(credential)
      finishConfirmation()
    } catch (cause) {
      fail(cause)
    }
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : cancelConfirmation())}
      title={t('confirm.title')}
      description={t('confirm.dialog.lead')}
      width={460}
      actions={
        <>
          <Button onClick={cancelConfirmation}>{t('common.cancel')}</Button>
          <Button variant="filled" disabled={busy || (method !== 'passkey' && secret.trim() === '')} onClick={() => (method === 'passkey' ? void withPasskey() : submit())}>
            {method === 'passkey' ? t('confirm.passkey') : t('confirm.submit')}
          </Button>
        </>
      }
    >
      <div className="grid gap-3">
        <SegmentedControl<Method>
          block
          label={t('challenge.methods')}
          value={method}
          onChange={(next) => patch({ method: next, secret: '', error: null })}
          items={[
            { id: 'password', label: t('auth.password') },
            { id: 'code', label: t('challenge.method.code') },
            { id: 'passkey', label: t('challenge.method.passkey') },
          ]}
        />
        <form
          className="grid gap-3"
          onSubmit={(event) => {
            event.preventDefault()
            if (method !== 'passkey' && secret.trim() !== '') submit()
          }}
        >
          {method === 'passkey' ? (
            <p className="text-sm text-muted-foreground">{t('challenge.subtitle.passkey')}</p>
          ) : (
            <TextField
              label={method === 'password' ? t('account.security.current') : t('confirm.code')}
              type={method === 'password' ? 'password' : 'text'}
              value={secret}
              onChange={(event) => patch({ secret: event.target.value })}
              autoComplete={method === 'password' ? 'current-password' : 'one-time-code'}
              autoFocus
            />
          )}
          {error ? <Callout tone="warning">{error}</Callout> : null}
        </form>
      </div>
    </Dialog>
  )
}
