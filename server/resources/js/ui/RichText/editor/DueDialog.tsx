import { useState } from 'react'
import { Dialog } from '../../Dialog'
import { DateField } from '../../kit'
import { useT } from '@/i18n'

type Props = { onApply: (date: string) => void; onClose: () => void }

export function DueDialog({ onApply, onClose }: Props) {
  const t = useT()
  const [date, setDate] = useState<string | null>(null)
  return (
    <Dialog
      onClose={onClose}
      title={t('rt.due.title')}
      width={420}
      cross="cancel"
      confirm={{ label: t('rt.insert'), run: () => (date ? onApply(date) : undefined), disabled: date === null }}
    >
      <div className="pt-1">
        <DateField label={t('rt.due.label')} value={date} onChange={setDate} />
      </div>
    </Dialog>
  )
}
