import { router } from '@inertiajs/react'
import { useState } from 'react'
import { useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { Dialog } from '@/ui/Dialog'
import { RadioList } from '@/ui/RadioList'

type Choice = 'keep' | 'delete'

type Props = { id: string; name: string; keepsOnDevices: boolean; onClose: () => void }

export function RemoveAppDialog({ id, name, keepsOnDevices, onClose }: Props) {
  const t = useT()
  const [choice, setChoice] = useState<Choice>('keep')
  const address = `/admin/apps/${encodeURIComponent(id)}`
  const remove = () => router.delete(choice === 'delete' ? `${address}?data=delete` : address, { onFinish: onClose })
  return (
    <Dialog
      onClose={onClose}
      title={t('store.remove.title', { name })}
      confirm={{ label: choice === 'delete' ? t('store.remove.confirmDelete', { name }) : t('store.uninstall'), run: remove, danger: choice === 'delete' }}
    >
      <div className="grid gap-3">
        <RadioList<Choice>
          label={t('store.remove.data')}
          value={choice}
          onChange={setChoice}
          options={[
            { id: 'keep', label: t('store.remove.keep'), hint: t('store.remove.keepHint') },
            { id: 'delete', label: t('store.remove.delete', { name }), hint: t('store.remove.deleteHint') },
          ]}
        />
        {keepsOnDevices ? <Callout tone="warning">{t('store.remove.devices', { name })}</Callout> : null}
        {choice === 'delete' ? <Callout tone="warning">{t('store.remove.forever', { name })}</Callout> : null}
      </div>
    </Dialog>
  )
}
