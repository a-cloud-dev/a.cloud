import { useState, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { TextField } from '@/ui/Fields'
import { notify } from '@/ui/dom/snackbar'

export function PasswordPolicyCard({ minLength }: { minLength: number }) {
  const t = useT()
  const [problem, setProblem] = useState<string | null>(null)
  function save(event: FormEvent<HTMLFormElement>): void {
    event.preventDefault()
    const value = Number(new FormData(event.currentTarget).get('minLength'))
    router.put(
      '/admin/security/password-policy',
      { minLength: value },
      {
        preserveScroll: true,
        onSuccess: () => {
          setProblem(null)
          notify(t('admin.security.saved'))
        },
        onError: () => setProblem(t('admin.security.lengthInvalid')),
      },
    )
  }
  return (
    <Card title={t('admin.security.passwordTitle')} description={t('admin.security.passwordBody')}>
      <form onSubmit={save} className="flex flex-wrap items-end gap-2">
        <div className="w-72">
          <TextField name="minLength" type="number" min={8} max={64} label={t('admin.security.minLength')} defaultValue={minLength} error={problem} />
        </div>
        <Button type="submit" variant="filled">
          {t('admin.security.save')}
        </Button>
      </form>
    </Card>
  )
}
