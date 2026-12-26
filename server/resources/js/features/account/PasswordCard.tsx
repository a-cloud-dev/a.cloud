import { useForm, usePage } from '@inertiajs/react'
import { notify } from '@/ui/dom/snackbar'
import { tNow, useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Checkbox, TextField } from '@/ui/Fields'

export function PasswordCard() {
  const t = useT()
  const { passwordMinLength } = usePage().props
  const form = useForm({ currentPassword: '', newPassword: '', confirm: '', endAppAccess: false })
  const { data, setData, errors, processing } = form
  const tooShort = data.newPassword.length > 0 && data.newPassword.length < passwordMinLength
  const mismatch = data.confirm.length > 0 && data.confirm !== data.newPassword
  const submit = () => {
    if (tooShort || mismatch || data.newPassword.length === 0) return
    form.transform((values) => ({ currentPassword: values.currentPassword, newPassword: values.newPassword, endAppAccess: values.endAppAccess }))
    form.put('/account/password', {
      preserveScroll: true,
      onSuccess: () => {
        form.reset()
        notify(tNow('account.security.changed'))
      },
      onError: () => form.reset('newPassword', 'confirm'),
    })
  }
  return (
    <Card title={t('account.security.password')} description={t('account.security.passwordBody')}>
      <form
        className="grid max-w-md gap-3"
        onSubmit={(event) => {
          event.preventDefault()
          submit()
        }}
      >
        <TextField label={t('account.security.current')} type="password" autoComplete="current-password" value={data.currentPassword} onChange={(event) => setData('currentPassword', event.target.value)} error={serverError(t, errors.currentPassword)} required />
        <TextField
          label={t('account.security.new')}
          type="password"
          autoComplete="new-password"
          value={data.newPassword}
          onChange={(event) => setData('newPassword', event.target.value)}
          helper={t('auth.setup.passwordHint', { n: passwordMinLength })}
          error={tooShort ? t('auth.setup.passwordShort', { n: passwordMinLength }) : serverError(t, errors.newPassword)}
          required
        />
        <TextField label={t('auth.setup.confirm')} type="password" autoComplete="new-password" value={data.confirm} onChange={(event) => setData('confirm', event.target.value)} error={mismatch ? t('auth.setup.mismatch') : null} required />
        <Checkbox label={t('account.security.endAppAccess')} checked={data.endAppAccess} onChange={(event) => setData('endAppAccess', event.target.checked)} />
        <div>
          <Button type="submit" variant="filled" disabled={processing}>
            {t('account.security.submit')}
          </Button>
        </div>
      </form>
    </Card>
  )
}
