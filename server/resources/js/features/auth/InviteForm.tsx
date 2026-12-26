import { Form, usePage } from '@inertiajs/react'
import type { InviteView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { TextField } from '@/ui/Fields'
import { AuthLayout } from './AuthLayout'

export function InviteForm({ invite, token }: { invite: InviteView; token: string }) {
  const t = useT()
  const format = useFormat()
  const { passwordMinLength } = usePage().props
  return (
    <AuthLayout title={t('auth.invite.title')} subtitle={t('auth.invite.subtitle')}>
      <Form action={`/invite/${token}`} method="post" className="grid gap-3">
        {({ errors, processing }) => (
          <>
            <TextField label={t('auth.invite.email')} value={invite.email} readOnly onChange={() => undefined} />
            <TextField name="username" label={t('auth.setup.username')} error={serverError(t, errors.username)} autoComplete="username" autoFocus required />
            <TextField name="password" type="password" label={t('auth.password')} helper={t('auth.setup.passwordHint', { n: passwordMinLength })} error={serverError(t, errors.password)} autoComplete="new-password" minLength={passwordMinLength} required />
            <Button type="submit" variant="filled" block disabled={processing}>
              {t('auth.invite.create')}
            </Button>
            <p className="text-center text-sm text-muted-foreground">{t('auth.invite.expires', { date: format.date(invite.expiresAt) })}</p>
          </>
        )}
      </Form>
    </AuthLayout>
  )
}
