import { useReducer } from 'react'
import { router } from '@inertiajs/react'
import type { Me, ProfileView } from '@/types/api'
import { sendPicture } from '@/http/picture'
import { useT } from '@/i18n'
import { Avatar, avatarUrl } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { FileButton } from '@/ui/FileButton'
import { Card } from '@/ui/Card'
import { SelectField, TextField } from '@/ui/Fields'
import { notify } from '@/ui/hooks/snackbar'
import { ImageIcon } from 'lucide-react'
import { timeZones } from './timeZones'

type State = { name: string; email: string; zone: string; errors: Record<string, string>; busy: boolean; failed: boolean }
type Change = Partial<State>

const merge = (state: State, change: Change): State => ({ ...state, ...change })

export function IdentityCard({ me, profile }: { me: Me; profile: ProfileView }) {
  const t = useT()
  const [state, patch] = useReducer(merge, { name: me.displayName, email: me.email ?? '', zone: profile.timeZone, errors: {}, busy: false, failed: false })
  const dirty = state.name !== me.displayName || state.email !== (me.email ?? '') || state.zone !== profile.timeZone
  const save = () => {
    patch({ busy: true, errors: {} })
    router.put('/account/profile', { displayName: state.name, email: state.email.trim() === '' ? null : state.email, timeZone: state.zone }, {
      preserveScroll: true,
      onSuccess: () => notify(t('account.identity.saved')),
      onError: (errors) => patch({ errors }),
      onFinish: () => patch({ busy: false }),
    })
  }
  async function upload(file: File): Promise<void> {
    patch({ failed: false })
    try {
      await sendPicture('/account/avatar', file)
      router.reload({ only: ['me', 'profile'] })
    } catch {
      patch({ failed: true })
    }
  }
  const remove = () => router.delete('/account/avatar', { preserveScroll: true })
  const editable = profile.canEditIdentity
  const error = (field: string) => (state.errors[field] ? t('account.identity.error') : undefined)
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
      {state.failed ? <Callout tone="warning">{t('account.avatar.failed')}</Callout> : null}
      <div className="grid max-w-120 gap-3">
        <TextField label={t('account.identity.name')} value={state.name} disabled={!editable} error={error('displayName')} onChange={(event) => patch({ name: event.target.value })} />
        <TextField label={t('account.identity.email')} type="email" value={state.email} disabled={!editable} error={error('email')} onChange={(event) => patch({ email: event.target.value })} />
        {me.email && !me.emailConfirmed ? <Callout tone="warning">{t('account.identity.emailUnconfirmed')}</Callout> : null}
        <SelectField label={t('account.identity.timeZone')} value={state.zone} onChange={(event) => patch({ zone: event.target.value })}>
          <option value="">{t('account.identity.zoneAuto')}</option>
          {timeZones().map((zone) => (
            <option key={zone} value={zone}>
              {zone}
            </option>
          ))}
        </SelectField>
        <p className="text-sm text-muted-foreground">{t('account.identity.zoneBody')}</p>
        <div>
          <Button variant="filled" disabled={!dirty || state.busy} onClick={save}>
            {t('common.save')}
          </Button>
        </div>
      </div>
    </Card>
  )
}
