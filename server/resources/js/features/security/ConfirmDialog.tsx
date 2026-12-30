import { useReducer } from 'react'
import { router } from '@inertiajs/react'
import type { ConfirmationMethods } from '@/types/api'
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
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { cancelConfirmation, finishConfirmation } from '@/http/confirmation'

type Method = 'password' | 'code' | 'passkey'
type State = { method: Method | null; secret: string; error: string | null; busy: boolean }
const initial: State = { method: null, secret: '', error: null, busy: false }
const WAYS: readonly Method[] = ['password', 'code', 'passkey']
const EVERY_WAY: ConfirmationMethods = { password: true, code: true, passkey: true, fresh: false }
const signOut = () => router.post('/logout')

const askWays = () => identityApi.confirmationMethods().catch(() => EVERY_WAY)

function useWays(): readonly Method[] | null {
  const has = useAsyncResult<ConfirmationMethods | null>('confirmation', askWays, null, 0)
  return has && WAYS.filter((way) => has[way])
}
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

export default function ConfirmBody() {
  const t = useT()
  const [state, patch] = useReducer(merge, initial)
  const { secret, error, busy } = state
  const ways = useWays()
  const method = state.method ?? ways?.[0] ?? null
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
  const labels: Record<Method, string> = { password: t('auth.password'), code: t('challenge.method.code'), passkey: t('challenge.method.passkey') }
  if (ways === null) return null
  if (method === null)
    return (
      <Dialog onClose={cancelConfirmation} title={t('confirm.title')} description={t('confirm.signInAgain')} width={460} confirm={{ label: t('confirm.signOutAndIn'), run: signOut }}>
        {null}
      </Dialog>
    )
  return (
    <Dialog
      onClose={cancelConfirmation}
      title={t('confirm.title')}
      description={t('confirm.dialog.lead')}
      width={460}
      confirm={{ label: method === 'passkey' ? t('confirm.passkey') : t('confirm.submit'), run: () => (method === 'passkey' ? void withPasskey() : submit()), disabled: busy || (method !== 'passkey' && secret.trim() === '') }}
    >
      <div className="grid gap-3">
        {ways.length > 1 ? (
          <SegmentedControl<Method>
            block
            label={t('challenge.methods')}
            value={method}
            onChange={(next) => patch({ method: next, secret: '', error: null })}
            items={ways.map((way) => ({ id: way, label: labels[way] }))}
          />
        ) : null}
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
        <div className="justify-self-start">
          <Button onClick={signOut}>{t('confirm.signOutAndIn')}</Button>
        </div>
      </div>
    </Dialog>
  )
}
