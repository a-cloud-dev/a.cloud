import { router } from '@inertiajs/react'
import type { Me, ProfileView } from '@/types/api'
import { sendPicture } from '@/http/picture'
import { useRequest } from '@/http/useRequest'
import { useT } from '@/i18n'
import { Avatar, avatarUrl } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { FileButton } from '@/ui/FileButton'
import { Card } from '@/ui/Card'
import { SelectField, TextField } from '@/ui/Fields'
import { useSettingsForm } from '@/ui/hooks/useSettingsForm'
import { ImageIcon } from 'lucide-react'
import { timeZones } from './timeZones'

type Draft = { displayName: string; email: string; chosenZone: string | null }

export function IdentityCard({ me, profile }: { me: Me; profile: ProfileView }) {
  const t = useT()
  const picture = useRequest()
  const { data, patch, save, errors, isDirty, processing } = useSettingsForm<Draft>({
    start: { displayName: me.displayName, email: me.email ?? '', chosenZone: null },
    address: '/account/profile',
    saved: t('account.identity.saved'),
    request: ({ displayName, email, chosenZone }) => ({ displayName, email: email.trim() === '' ? null : email, timeZone: chosenZone ?? profile.timeZone }),
    settled: (draft) => ({ ...draft, chosenZone: null }),
  })
  const upload = (file: File) =>
    picture.run(async () => {
      await sendPicture('/account/avatar', file)
      router.reload({ only: ['me', 'profile'] })
    })
  const remove = () => router.delete('/account/avatar', { preserveScroll: true })
  const editable = profile.canEditIdentity
  const error = (field: 'displayName' | 'email') => (errors[field] ? t('account.identity.error') : undefined)
  return (
    <Card title={t('account.profile.basic')} description={editable ? t('account.identity.body') : t('account.identity.managed')}>
      <div className="flex flex-wrap items-center gap-3">
        <Avatar name={me.displayName} id={me.id} size={56} src={avatarUrl(me.id, profile.avatarVersion)} />
        <FileButton icon={ImageIcon} accept="image/png,image/jpeg,image/webp" label={t('account.avatar.change')} onPick={(file) => void upload(file)} />
        {profile.avatarVersion === null ? null : (
          <Button variant="quiet" onClick={remove}>
            {t('account.avatar.remove')}
          </Button>
        )}
      </div>
      {picture.error ? <Callout tone="warning">{t('account.avatar.failed')}</Callout> : null}
      <div className="grid max-w-120 gap-3">
        <TextField label={t('account.identity.name')} value={data.displayName} disabled={!editable} error={error('displayName')} onChange={(event) => patch({ displayName: event.target.value })} />
        <TextField label={t('account.identity.email')} type="email" value={data.email} disabled={!editable} error={error('email')} onChange={(event) => patch({ email: event.target.value })} />
        {me.email && !me.emailConfirmed ? <Callout tone="warning">{t('account.identity.emailUnconfirmed')}</Callout> : null}
        <SelectField label={t('account.identity.timeZone')} value={data.chosenZone ?? profile.timeZone} onChange={({ target }) => patch({ chosenZone: target.value === profile.timeZone ? null : target.value })}>
          <option value="">{t('account.identity.zoneAuto')}</option>
          {timeZones().map((zone) => (
            <option key={zone} value={zone}>
              {zone}
            </option>
          ))}
        </SelectField>
        <p className="text-sm text-muted-foreground">{t('account.identity.zoneBody')}</p>
        <div>
          <Button variant="filled" disabled={!isDirty || processing} onClick={save}>
            {t('common.save')}
          </Button>
        </div>
      </div>
    </Card>
  )
}
