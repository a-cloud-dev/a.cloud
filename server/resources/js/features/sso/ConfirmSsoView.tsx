import { router } from '@inertiajs/react'
import type { SsoConfirmView } from '@/types/api'
import { AccountPage } from '@/features/account'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { postConfirmed } from './postConfirmed'

export function ConfirmSsoView({ link }: { link: SsoConfirmView }) {
  const t = useT()
  return (
    <AccountPage title={t('sso.confirm.title')} lead={t('sso.confirm.lead')}>
      <Card>
        <p className="text-base">{t('sso.confirm.text', { provider: link.provider, email: link.email ?? '' })}</p>
        <div className="flex gap-2">
          <Button variant="filled" onClick={() => postConfirmed('/account/sso/confirm')}>
            {t('sso.confirm.accept')}
          </Button>
          <Button variant="outlined" onClick={() => router.delete('/account/sso/confirm')}>
            {t('sso.confirm.cancel')}
          </Button>
        </div>
      </Card>
    </AccountPage>
  )
}
