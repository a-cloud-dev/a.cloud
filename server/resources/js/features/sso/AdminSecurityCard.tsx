import { router } from '@inertiajs/react'
import type { EnrolledUser, SsoSettings } from '@/types/api'
import { whenConfirmed } from '@/http/confirmation'
import { useT } from '@/i18n'
import { Avatar } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { SelectField } from '@/ui/Fields'

type Props = { settings: SsoSettings; enrolled: EnrolledUser[] }

export function AdminSecurityCard({ settings, enrolled }: Props) {
  const t = useT()
  return (
    <Card title={t('admin.twofactor.title')} description={t('admin.twofactor.body')} label={t('admin.twofactor.policy')}>
      <div className="max-w-80">
        <SelectField label={t('admin.twofactor.policy')} value={settings.twoFactorPolicy} onChange={(event) => {
          const twoFactorPolicy = event.target.value
          whenConfirmed((onError) => router.put('/admin/sso/settings', { ...settings, twoFactorPolicy }, { preserveScroll: true, onError }))
        }}>
          <option value="off">{t('admin.twofactor.off')}</option>
          <option value="optional">{t('admin.twofactor.optional')}</option>
          <option value="admins">{t('admin.twofactor.admins')}</option>
          <option value="all">{t('admin.twofactor.all')}</option>
        </SelectField>
      </div>
      <section aria-label={t('admin.twofactor.enrolled')}>
        <h3 className="mb-1 text-sm font-medium">{t('admin.twofactor.enrolled')}</h3>
        {enrolled.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t('admin.twofactor.nobody')}</p>
        ) : (
          <ul>
            {enrolled.map((user) => (
              <li key={user.id} className="flex min-h-row items-center gap-3 border-t border-border">
                <Avatar name={user.username} id={user.id} size={28} />
                <span className="flex-1 text-base">{user.username}</span>
                <Button variant="text" onClick={() => whenConfirmed((onError) => router.delete(`/admin/users/${user.id}/second-factor`, { preserveScroll: true, onError }))}>
                  {t('admin.twofactor.reset')}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </Card>
  )
}
