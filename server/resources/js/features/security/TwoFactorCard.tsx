import { useReducer } from 'react'
import { router } from '@inertiajs/react'
import type { SecurityOverview, TotpSetup as Setup } from '@/types/api'
import { identityApi } from '@/http/identity'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Dialog } from '@/ui/Dialog'
import { TextField } from '@/ui/Fields'
import { Item, List } from '@/ui/List'
import { StatusChip } from '@/ui/kit'
import { notifyFailure } from '@/ui/dom/signedOutNotice'
import { PasskeysCard } from './PasskeysCard'
import { RecoveryCodes } from './RecoveryCodes'
import { TotpSetup } from './TotpSetup'
import { LockIcon, ShieldIcon } from 'lucide-react'

type Ask = 'recovery' | 'remove' | null
type State = { setup: Setup | null; password: string; codes: string[]; failed: boolean; asking: Ask }
const initial: State = { setup: null, password: '', codes: [], failed: false, asking: null }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

export function TwoFactorCard({ security }: { security: SecurityOverview }) {
  const t = useT()
  const [state, patch] = useReducer(merge, initial)
  const { setup, password, codes, failed, asking } = state
  const run = () => {
    if (asking === 'remove') {
      router.delete('/account/security/totp', { preserveScroll: true, onSuccess: () => patch({ asking: null }), onError: () => patch({ failed: true }) })
      return
    }
    identityApi.regenerateRecovery().then(
      (result) => patch({ codes: result.codes, asking: null, failed: false }),
      () => patch({ failed: true }),
    )
  }
  const submit = () => {
    const secret = password === '' ? null : password
    identityApi.confirm({ currentPassword: security.hasPassword ? secret : null, code: security.hasPassword ? null : secret }).then(run, () => patch({ failed: true }))
  }
  const close = () => patch({ asking: null, password: '', failed: false })
  return (
    <>
      <Card title={t('twofactor.title')} description={t('twofactor.body')}>
        {security.mustEnroll ? <Callout tone="warning">{t('twofactor.required')}</Callout> : null}
        <p className="text-sm text-muted-foreground">{t('twofactor.policy', { policy: security.twoFactorPolicy })}</p>
        <List plain label={t('twofactor.title')}>
          <Item
            icon={ShieldIcon}
            title={t('twofactor.totp.name')}
            description={t('twofactor.totp.body')}
            trailing={
              <>
                <StatusChip label={security.totpEnabled ? t('twofactor.totp.on') : t('twofactor.totp.off')} signal={security.totpEnabled ? 'green' : 'gray'} />
                {security.totpEnabled ? (
                  <Button variant="text" compact onClick={() => patch({ asking: 'remove' })}>
                    {t('twofactor.totp.remove')}
                  </Button>
                ) : (
                  <Button variant="tonal" compact onClick={() => void identityApi.beginTotp().then((next) => patch({ setup: next }), notifyFailure)}>
                    {t('twofactor.totp.start')}
                  </Button>
                )}
              </>
            }
          />
          {security.totpEnabled ? (
            <Item
              icon={LockIcon}
              title={t('twofactor.recovery.name')}
              description={t('twofactor.recovery.left', { n: security.recoveryRemaining })}
              trailing={
                <Button variant="text" compact onClick={() => patch({ asking: 'recovery' })}>
                  {t('twofactor.recovery.new')}
                </Button>
              }
            />
          ) : null}
        </List>
      </Card>
      <PasskeysCard security={security} />
      {setup ? <TotpSetup setup={setup} onClose={() => patch({ setup: null })} /> : null}
      {asking ? (
        <Dialog
          onClose={close}
          title={asking === 'remove' ? t('twofactor.totp.remove') : t('twofactor.recovery.new')}
          confirm={{ label: t('twofactor.confirmAction'), run: submit, danger: asking === 'remove' }}
        >
          <TextField
            label={security.hasPassword ? t('account.security.current') : t('confirm.code')}
            type={security.hasPassword ? 'password' : 'text'}
            value={password}
            onChange={(event) => patch({ password: event.target.value })}
            error={failed ? t('twofactor.failed') : null}
            autoFocus
          />
        </Dialog>
      ) : null}
      {codes.length > 0 ? (
        <Dialog
          onClose={() => patch({ codes: [] })}
          title={t('twofactor.recovery.new')}
          actions={
            <Button variant="filled" onClick={() => patch({ codes: [] })}>
              {t('twofactor.done')}
            </Button>
          }
        >
          <RecoveryCodes codes={codes} />
        </Dialog>
      ) : null}
    </>
  )
}
