import { useState } from 'react'
import { Form, router } from '@inertiajs/react'
import type { ChallengeView } from '@/types/api'
import { identityApi } from '@/http/identity'
import { useRequest } from '@/http/useRequest'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { TextField } from '@/ui/Fields'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { getPasskey } from '@/ui/dom/passkey'
import { AuthLayout } from './AuthLayout'

type Method = 'code' | 'recovery' | 'passkey'

export function ChallengeForm({ challenge }: { challenge: ChallengeView }) {
  const t = useT()
  const [choice, setMethod] = useState<Method | null>(null)
  const method: Method = choice ?? (challenge.hasTotp ? 'code' : challenge.hasPasskey ? 'passkey' : 'recovery')
  const { error, run } = useRequest()
  const signInWithPasskey = () =>
    run(async () => {
      const credential = await getPasskey(await identityApi.challengeOptions())
      router.post('/login/challenge/passkey', credential)
    })
  return (
    <AuthLayout title={t('challenge.title')} subtitle={t(method === 'passkey' ? 'challenge.subtitle.passkey' : method === 'recovery' ? 'challenge.subtitle.recovery' : 'challenge.subtitle.code')}>
      <SegmentedControl<Method>
        block
        label={t('challenge.methods')}
        value={method}
        onChange={setMethod}
        items={[
          ...(challenge.hasTotp ? [{ id: 'code' as const, label: t('challenge.method.code') }] : []),
          ...(challenge.hasPasskey ? [{ id: 'passkey' as const, label: t('challenge.method.passkey') }] : []),
          { id: 'recovery' as const, label: t('challenge.method.recovery') },
        ]}
      />
      {method === 'passkey' ? (
        <div className="grid gap-3">
          {error ? <Callout tone="warning">{t('passkeys.failed')}</Callout> : null}
          <Button variant="filled" block onClick={() => void signInWithPasskey()}>
            {t('challenge.passkey')}
          </Button>
        </div>
      ) : (
        <Form action="/login/challenge" method="post" className="grid gap-3" resetOnError={['code']} key={method}>
          {({ errors, processing }) => (
            <>
              <TextField
                name="code"
                label={method === 'code' ? t('challenge.code') : t('challenge.recoveryCode')}
                autoComplete="one-time-code"
                inputMode={method === 'code' ? 'numeric' : 'text'}
                error={serverError(t, errors.code)}
                autoFocus
                required
              />
              <Button type="submit" variant="filled" block disabled={processing}>
                {t('challenge.submit')}
              </Button>
            </>
          )}
        </Form>
      )}
    </AuthLayout>
  )
}
