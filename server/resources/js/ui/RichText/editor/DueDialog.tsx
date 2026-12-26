import { useState } from 'react'
import { Button } from '../../Button'
import { Dialog } from '../../Dialog'
import { DateField } from '../../kit'
import { useT } from '@/i18n'

type Props = { lang: string; onApply: (date: string) => void; onClose: () => void }

export function DueDialog({ lang, onApply, onClose }: Props) {
  const t = useT()
  const [date, setDate] = useState<string | null>(null)
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onClose())}
      title={t('rt.due.title')}
      width={420}
      closeLabel={t('rt.cancel')}
      actions={
        <>
          <Button variant="text" onClick={onClose}>
            {t('rt.cancel')}
          </Button>
          <Button variant="filled" disabled={date === null} onClick={() => (date ? onApply(date) : undefined)}>
            {t('rt.insert')}
          </Button>
        </>
      }
    >
      <div className="pt-1">
        <DateField label={t('rt.due.label')} openLabel={t('rt.due.open')} locale={lang === 'de' ? 'de' : 'en'} value={date} onChange={setDate} />
      </div>
    </Dialog>
  )
}
