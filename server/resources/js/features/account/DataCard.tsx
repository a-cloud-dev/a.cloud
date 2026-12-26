import { useReducer } from 'react'
import { router } from '@inertiajs/react'
import { CONFIRMATION_REQUIRED, askConfirmation } from '@/http/confirmation'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Dialog } from '@/ui/Dialog'
import { TextField } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'
import { DownloadIcon, Trash2Icon } from 'lucide-react'

type State = { open: boolean; secret: string; error: boolean }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

export function DataCard({ username, withPassword }: { username: string; withPassword: boolean }) {
  const t = useT()
  const [state, patch] = useReducer(merge, { open: false, secret: '', error: false })
  const remove = (): void =>
    router.delete('/account', {
      data: withPassword ? { password: state.secret } : { username: state.secret },
      onError: (errors) => {
        if (errors.confirmation === CONFIRMATION_REQUIRED) askConfirmation(remove)
        else patch({ error: true })
      },
    })
  return (
    <Card title={t('account.data.title')} description={t('account.data.body')}>
      <SettingRow title={t('account.data.export')} description={t('account.data.exportBody')}>
        <Button icon={DownloadIcon} href="/account/export.zip" download>
          {t('account.data.exportAction')}
        </Button>
      </SettingRow>
      <SettingRow title={t('account.delete.title')} description={t('account.delete.body')}>
        <Button variant="danger" icon={Trash2Icon} onClick={() => patch({ open: true, secret: '', error: false })}>
          {t('account.delete.action')}
        </Button>
      </SettingRow>
      <Dialog
        open={state.open}
        onClose={() => patch({ open: false })}
        title={t('account.delete.title')}
        description={t('account.delete.warning')}
        confirm={{ label: t('account.delete.confirm'), run: remove, disabled: state.secret === '', danger: true }}
      >
        <div className="grid gap-3">
          {withPassword ? null : <p className="text-sm text-muted-foreground">{t('account.delete.confirmHint')}</p>}
          {state.error ? <Callout tone="warning">{withPassword ? t('account.delete.wrongPassword') : t('account.delete.wrongName')}</Callout> : null}
          <TextField
            label={withPassword ? t('account.delete.password') : t('account.delete.typeName', { name: username })}
            type={withPassword ? 'password' : 'text'}
            autoComplete={withPassword ? 'current-password' : 'off'}
            value={state.secret}
            onChange={(event) => patch({ secret: event.target.value, error: false })}
          />
        </div>
      </Dialog>
    </Card>
  )
}
