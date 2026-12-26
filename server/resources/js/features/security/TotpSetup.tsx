import { useReducer } from 'react'
import { router } from '@inertiajs/react'
import type { TotpSetup as Setup } from '@/types/api'
import { identityApi } from '@/http/identity'
import { useT } from '@/i18n'
import { MediaFrame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { TextField } from '@/ui/Fields'
import { Steps } from '@/ui/Steps'
import { RecoveryCodes } from './RecoveryCodes'

type Props = { setup: Setup; onClose: () => void }
type State = { step: number; code: string; codes: string[]; failed: boolean }
const initial: State = { step: 0, code: '', codes: [], failed: false }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

export function TotpSetup({ setup, onClose }: Props) {
  const t = useT()
  const [state, patch] = useReducer(merge, initial)
  const { step, code, codes, failed } = state
  const confirm = () =>
    identityApi.confirmTotp({ code }).then(
      (result) => {
        patch({ codes: result.codes, failed: false, step: 2 })
        router.reload({ only: ['security'] })
      },
      () => patch({ failed: true }),
    )
  return (
    <Dialog
      onClose={onClose}
      title={t('twofactor.totp.start')}
      width={560}
      actions={
        step === 0 ? (
          <>
            <Button onClick={onClose}>{t('common.cancel')}</Button>
            <Button variant="filled" onClick={() => patch({ step: 1 })}>
              {t('twofactor.next')}
            </Button>
          </>
        ) : step === 1 ? (
          <>
            <Button onClick={() => patch({ step: 0 })}>{t('common.back')}</Button>
            <Button variant="filled" disabled={code.trim() === ''} onClick={() => void confirm()}>
              {t('twofactor.totp.confirm')}
            </Button>
          </>
        ) : (
          <Button variant="filled" onClick={onClose}>
            {t('twofactor.done')}
          </Button>
        )
      }
    >
      <div className="grid gap-4">
        <Steps label={t('twofactor.totp.start')} current={step} steps={[t('twofactor.step.scan'), t('twofactor.step.confirm'), t('twofactor.step.codes')]} />
        {step === 0 ? (
          <div className="grid justify-items-center gap-3">
            <p className="text-center text-base text-muted-foreground">{t('twofactor.scan.hint')}</p>
            <MediaFrame src={setup.qrDataUri} alt={t('twofactor.totp.qr')} width={200} height={200} className="bg-white p-2" />
            <p className="font-mono text-sm tracking-wider break-all text-muted-foreground">{setup.secret}</p>
          </div>
        ) : null}
        {step === 1 ? (
          <div className="grid gap-3">
            <p className="text-base text-muted-foreground">{t('twofactor.confirm.hint')}</p>
            <TextField label={t('challenge.code')} value={code} onChange={(event) => patch({ code: event.target.value })} autoComplete="one-time-code" error={failed ? t('twofactor.failed') : null} autoFocus />
          </div>
        ) : null}
        {step === 2 ? <RecoveryCodes codes={codes} /> : null}
      </div>
    </Dialog>
  )
}
