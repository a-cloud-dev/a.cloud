import { useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import type { LoginFlowView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Tag } from '@/ui/kit'
import { notify } from '@/ui/dom/snackbar'
import { CONFIRMATION_REQUIRED, askConfirmation } from '@/http/confirmation'
import { AuthLayout } from './AuthLayout'
import { MonitorSmartphoneIcon } from 'lucide-react'

export function ConnectClient({ flow }: { flow: LoginFlowView }) {
  const t = useT()
  const { url, props } = usePage()
  const [state, setState] = useState<'idle' | 'sending' | 'failed'>('idle')
  const token = new URL(url, 'http://local').pathname.split('/').filter(Boolean).pop() ?? ''
  const allow = () => {
    setState('sending')
    router.post(
      `/login/flow/${token}`,
      {},
      {
        onSuccess: () => notify(t('auth.flow.doneBody', { client: flow.clientName })),
        onError: (errors) => {
          if (errors.confirmation === CONFIRMATION_REQUIRED) {
            setState('idle')
            askConfirmation(allow)
            return
          }
          setState('failed')
        },
        onHttpException: () => {
          setState('failed')
          return false
        },
      },
    )
  }
  const chip = <Tag icon={<MonitorSmartphoneIcon />}>{flow.clientName}</Tag>
  return (
    <AuthLayout title={t('auth.flow.title')} subtitle={t('auth.flow.body', { client: flow.clientName, name: props.me?.displayName ?? '' })} hero={chip}>
      {state === 'failed' ? <Callout tone="warning">{t('error.generic')}</Callout> : null}
      <div className="flex justify-end gap-2">
        <Button variant="outlined" onClick={() => router.visit('/files')}>
          {t('common.cancel')}
        </Button>
        <Button variant="filled" disabled={state === 'sending'} onClick={allow}>
          {t('auth.flow.allow')}
        </Button>
      </div>
    </AuthLayout>
  )
}
