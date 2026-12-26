import { useState } from 'react'
import { useT } from '@/i18n'
import { Button } from '../../Button'
import { Dialog } from '../../Dialog'
import { TextField } from '../../Fields'
import { normalizeHref } from '@/href'

type Props = { initial: string; canRemove: boolean; onApply: (href: string) => void; onRemove: () => void; onClose: () => void }

export function LinkDialog({ initial, canRemove, onApply, onRemove, onClose }: Props) {
  const t = useT()
  const [typed, setTyped] = useState<string | null>(null)
  const value = typed ?? initial
  const href = normalizeHref(value)
  const invalid = value.trim().length > 0 && href === null
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onClose())}
      title={t('rt.link.title')}
      width={460}
      actions={
        <>
          {canRemove ? (
            <Button variant="text" onClick={onRemove}>
              {t('rt.link.remove')}
            </Button>
          ) : null}
          <Button variant="text" onClick={onClose}>
            {t('common.cancel')}
          </Button>
          <Button variant="filled" disabled={href === null} onClick={() => (href ? onApply(href) : undefined)}>
            {t('rt.apply')}
          </Button>
        </>
      }
    >
      <TextField
        label={t('rt.link.url')}
        value={value}
        autoFocus
        error={invalid ? t('rt.link.invalid') : null}
        onChange={(event) => setTyped(event.target.value)}
        onKeyDown={(event) => (event.key === 'Enter' && href ? onApply(href) : undefined)}
      />
    </Dialog>
  )
}
