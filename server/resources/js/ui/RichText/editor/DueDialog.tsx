import { useState } from 'react'
import { Button } from '../../Button'
import { Dialog } from '../../Dialog'
import { DateField } from '../../kit'
import { useLabels } from '../labels'

type Props = { lang: string; onApply: (date: string) => void; onClose: () => void }

export function DueDialog({ lang, onApply, onClose }: Props) {
  const t = useLabels()
  const [date, setDate] = useState<string | null>(null)
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onClose())}
      title={t('due.title')}
      width={420}
      closeLabel={t('cancel')}
      actions={
        <>
          <Button variant="text" onClick={onClose}>
            {t('cancel')}
          </Button>
          <Button variant="filled" disabled={date === null} onClick={() => (date ? onApply(date) : undefined)}>
            {t('insert')}
          </Button>
        </>
      }
    >
      <div className="pt-1">
        <DateField label={t('due.label')} openLabel={t('due.open')} locale={lang === 'de' ? 'de' : 'en'} value={date} onChange={setDate} />
      </div>
    </Dialog>
  )
}
