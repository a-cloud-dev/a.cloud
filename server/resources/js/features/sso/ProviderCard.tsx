import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { ProviderView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { CopyField } from '@/ui/CopyField'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { StatusChip } from '@/ui/kit'
import { PencilIcon } from 'lucide-react'

export function ProviderCard({ provider, onEdit }: { provider: ProviderView; onEdit: () => void }) {
  const t = useT()
  const [removing, setRemoving] = useState(false)
  const copy = { copyLabel: t('common.copy'), copiedLabel: t('common.copied'), failedLabel: t('error.generic') }
  return (
    <Card label={provider.label}>
      <header className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <h3 className="text-base font-medium">{provider.label}</h3>
          <p className="truncate text-sm text-muted-foreground">{provider.issuer}</p>
        </div>
        <StatusChip label={provider.isEnabled ? t('admin.sso.enabledState') : t('admin.sso.disabledState')} signal={provider.isEnabled ? 'green' : 'gray'} />
      </header>
      <CopyField label={t('admin.sso.callbackLabel')} value={provider.callbackUrl} {...copy} />
      <CopyField label={t('admin.sso.backchannelLabel')} value={provider.backchannelLogoutUrl} {...copy} />
      <footer className="flex gap-2">
        <Button variant="outlined" icon={PencilIcon} onClick={onEdit}>
          {t('admin.sso.edit')}
        </Button>
        <Button onClick={() => setRemoving(true)}>{t('admin.sso.delete')}</Button>
      </footer>
      {removing ? (
        <InlineConfirm
          title={t('admin.sso.deleteTitle', { name: provider.label })}
          description={t('admin.sso.deleteBody')}
          confirmLabel={t('admin.sso.delete')}
          cancelLabel={t('common.cancel')}
          onCancel={() => setRemoving(false)}
          onConfirm={() => router.delete(`/admin/sso/providers/${provider.id}`, { preserveScroll: true, onSuccess: () => setRemoving(false) })}
        />
      ) : null}
    </Card>
  )
}
