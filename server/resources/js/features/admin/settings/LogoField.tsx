import { router } from '@inertiajs/react'
import { sendPicture } from '@/http/picture'
import { useRequest } from '@/http/useRequest'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { FileButton } from '@/ui/FileButton'
import { SettingRow } from '@/ui/SettingRow'
import { notify } from '@/ui/dom/snackbar'
import { ImageIcon } from 'lucide-react'

export function LogoField({ version }: { version: number | null }) {
  const t = useT()
  const { busy, error, run } = useRequest()
  const upload = (file: File) =>
    run(async () => {
      await sendPicture('/admin/settings/logo', file)
      router.reload({ only: ['settings', 'instance'] })
      notify(t('admin.settings.logoUploaded'))
    })
  const remove = () =>
    router.delete('/admin/settings/logo', { preserveScroll: true, onSuccess: () => notify(t('admin.settings.logoRemoved')) })
  return (
    <div className="grid gap-3">
      <SettingRow title={t('admin.settings.logo')} description={version === null ? t('admin.settings.logoNone') : t('admin.settings.logoBody')}>
        <span className="flex items-center gap-2">
          {version === null ? null : <img src={`/instance/logo?v=${version}`} alt="" className="size-8 rounded-sm border border-border object-contain" />}
          <FileButton icon={ImageIcon} accept="image/png,image/jpeg,image/webp" disabled={busy} label={version === null ? t('admin.settings.logoChoose') : t('admin.settings.logoReplace')} onPick={(file) => void upload(file)} />
          {version === null ? null : (
            <Button variant="quiet" onClick={remove}>
              {t('admin.settings.logoRemove')}
            </Button>
          )}
        </span>
      </SettingRow>
      {error ? <Callout tone="warning">{t('admin.settings.error.logo')}</Callout> : null}
    </div>
  )
}
