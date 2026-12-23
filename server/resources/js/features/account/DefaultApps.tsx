import { router, usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { SelectField } from '@/ui/Fields'

export function DefaultApps() {
  const t = useT()
  const { openers } = usePage().props
  const apps = openers?.apps ?? []
  const extensions = [...new Set(apps.flatMap((app) => app.extensions))].sort()
  if (extensions.length === 0) return null
  const choose = (extension: string, app: string) => router.put('/account/openers', { extension, app: app === '' ? null : app }, { preserveScroll: true })
  return (
    <Card title={t('account.appFiles.defaults')}>
      <div className="flex flex-col gap-3">
        {extensions.map((extension) => (
          <SelectField key={extension} label={t('account.appFiles.defaultFor', { extension })} value={openers?.defaults[extension] ?? ''} onChange={(event) => choose(extension, event.target.value)}>
            <option value="">{t('account.appFiles.automatic')}</option>
            {apps.filter((app) => app.extensions.includes(extension)).map((app) => (
              <option key={app.id} value={app.id}>
                {app.name}
              </option>
            ))}
          </SelectField>
        ))}
      </div>
    </Card>
  )
}
