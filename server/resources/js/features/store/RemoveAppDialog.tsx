import { router } from '@inertiajs/react'
import { useState } from 'react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog } from '@/ui/Dialog'
import { RadioList } from '@/ui/RadioList'

type Choice = 'keep' | 'delete'

export function RemoveAppDialog({ id, name, onClose }: { id: string; name: string; onClose: () => void }) {
  const t = useT()
  const [choice, setChoice] = useState<Choice>('keep')
  const address = `/admin/apps/${encodeURIComponent(id)}`
  const remove = () => router.delete(choice === 'delete' ? `${address}?data=delete` : address, { onFinish: onClose })
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onClose())}
      title={t('store.remove.title', { name })}
      actions={
        <>
          <Button onClick={onClose}>{t('store.keys.cancel')}</Button>
          <Button variant={choice === 'delete' ? 'danger' : 'filled'} onClick={remove}>
            {choice === 'delete' ? t('store.remove.confirmDelete', { name }) : t('store.uninstall')}
          </Button>
        </>
      }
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
        {choice === 'delete' ? <Callout tone="warning">{t('store.remove.forever', { name })}</Callout> : null}
      </div>
    </Dialog>
  )
}
