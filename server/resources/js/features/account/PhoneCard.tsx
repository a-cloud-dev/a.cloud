import { useState } from 'react'
import { router } from '@inertiajs/react'
import { httpApi } from '@/http/client'
import { useRequest } from '@/http/useRequest'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { CopyField } from '@/ui/CopyField'
import { MediaFrame } from '@/ui/Box'

export function PhoneCard({ address }: { address: string }) {
  const t = useT()
  const [code, setCode] = useState<string | null>(null)
  const { error, busy, run } = useRequest()
  const show = () =>
    void run(async () => {
      const made = await httpApi.createToken({ name: t('account.devices.phoneName'), app: null, phone: true })
      setCode(made.qr)
      router.reload({ only: ['tokens'] })
    })
  return (
    <Card title={t('account.devices.phone')} description={t('account.devices.phoneBody')}>
      {code ? (
        <div className="grid justify-items-start gap-3">
          <MediaFrame src={code} alt={t('account.devices.qr')} width={220} height={220} className="bg-white p-2" />
          <p className="text-sm text-muted-foreground">{t('account.devices.qrWarning')}</p>
          <Button variant="outlined" onClick={() => setCode(null)}>
            {t('share.done')}
          </Button>
        </div>
      ) : (
        <div className="grid justify-items-start gap-2">
          <Button variant="filled" disabled={busy} onClick={show}>
            {t('account.devices.showCode')}
          </Button>
          {error ? <p className="text-sm text-destructive">{error}</p> : null}
        </div>
      )}
      <div className="max-w-md">
        <CopyField label={t('account.devices.address')} value={address} />
      </div>
    </Card>
  )
}
