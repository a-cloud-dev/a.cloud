import { useState } from 'react'
import { usePage } from '@inertiajs/react'
import type { FileEntry, OpenerApp } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Checkbox } from '@/ui/Fields'
import { RadioList } from '@/ui/RadioList'
import { launch, openWith } from './launch'
import { appsFor, extensionOf } from './match'

function Choices({ entry, apps, preferred }: { entry: FileEntry; apps: readonly OpenerApp[]; preferred: string }) {
  const t = useT()
  const [picked, setPicked] = useState<string | null>(null)
  const app = picked ?? preferred
  const [always, setAlways] = useState(false)
  const extension = extensionOf(entry.name)
  const open = () => {
    openWith.set(null)
    launch(entry.id, app, always)
  }
  return (
    <Dialog
      open
      onOpenChange={(next) => (next ? undefined : openWith.set(null))}
      title={t('files.openWith.title', { name: entry.name })}
      closeLabel={t('common.close')}
      width={420}
      actions={
        <>
          <Button variant="text" onClick={() => openWith.set(null)}>
            {t('common.cancel')}
          </Button>
          <Button variant="filled" onClick={open}>
            {t('files.action.open')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <RadioList label={t('files.openWith.apps')} value={app} onChange={setPicked} options={apps.map((one) => ({ id: one.id, label: one.name }))} />
        {extension ? <Checkbox label={t('files.openWith.always', { extension })} checked={always} onChange={(event) => setAlways(event.target.checked)} /> : null}
      </div>
    </Dialog>
  )
}

export function OpenWithDialog({ entry }: { entry: FileEntry }) {
  const { openers } = usePage().props
  const apps = appsFor(openers, entry)
  const preferred = apps.find((app) => app.id === openers?.defaults[extensionOf(entry.name)]) ?? apps[0]
  return preferred ? <Choices key={entry.id} entry={entry} apps={apps} preferred={preferred.id} /> : null
}
