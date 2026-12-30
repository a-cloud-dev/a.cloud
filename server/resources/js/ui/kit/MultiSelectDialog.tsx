import { useT } from '@/i18n'
import { Button } from '../Button'
import { Dialog } from '../Dialog'
import { FoundOptions } from './FoundOptions'
import type { MultiOption } from './MultiSelectField'

type Props = { label: string; options: readonly MultiOption[]; value: readonly string[]; some?: readonly string[]; onToggle: (id: string, on: boolean) => void; onCreate?: (name: string) => void; onClose: () => void }

export function MultiSelectDialog({ label, options, value, some, onToggle, onCreate, onClose }: Props) {
  const t = useT()
  return (
    <Dialog title={label} width={400} onClose={onClose} actions={<Button variant="filled" onClick={onClose}>{t('common.close')}</Button>}>
      <div className="-mx-1">
        <FoundOptions label={label} options={options} value={value} some={some} onToggle={(id) => onToggle(id, !value.includes(id))} onCreate={onCreate} />
      </div>
    </Dialog>
  )
}
