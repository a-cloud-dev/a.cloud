import { useReducer } from 'react'
import { router } from '@inertiajs/react'
import { sendPicture } from '@/http/picture'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { FileButton } from '@/ui/FileButton'
import { SettingRow } from '@/ui/SettingRow'
import { notify } from '@/ui/hooks/snackbar'
import { ImageIcon } from 'lucide-react'

type State = { busy: boolean; failed: boolean }

export function LogoField({ version }: { version: number | null }) {
  const t = useT()
  const [state, patch] = useReducer((current: State, next: Partial<State>) => ({ ...current, ...next }), { busy: false, failed: false })
  async function upload(file: File): Promise<void> {
    patch({ busy: true, failed: false })
    try {
      await sendPicture('/admin/settings/logo', file)
      router.reload({ only: ['settings', 'instance'] })
      notify(t('admin.settings.logoUploaded'))
    } catch {
      patch({ failed: true })
    } finally {
      patch({ busy: false })
    }
  }
  const remove = () =>
    router.delete('/admin/settings/logo', { preserveScroll: true, onSuccess: () => notify(t('admin.settings.logoRemoved')) })
  return (
    <div className="grid gap-3">
      <SettingRow title={t('admin.settings.logo')} description={version === null ? t('admin.settings.logoNone') : t('admin.settings.logoBody')}>
        <span className="flex items-center gap-2">
          {version === null ? null : <img src={`/instance/logo?v=${version}`} alt="" className="size-8 rounded-sm border border-border object-contain" />}
          <FileButton icon={ImageIcon} accept="image/png,image/jpeg,image/webp" disabled={state.busy} label={version === null ? t('admin.settings.logoChoose') : t('admin.settings.logoReplace')} onPick={(file) => void upload(file)} />
          {version === null ? null : (
            <Button variant="quiet" onClick={remove}>
              {t('admin.settings.logoRemove')}
            </Button>
          )}
        </span>
      </SettingRow>
      {state.failed ? <Callout tone="warning">{t('admin.settings.error.logo')}</Callout> : null}
    </div>
  )
}
