import { useState } from 'react'
import { useLabels, type RichTextLabel } from '../labels'
import { Button } from '../../Button'
import { Dialog } from '../../Dialog'
import { TextField } from '../../Fields'
import { Select } from '../../kit'
import { STATUS_COLORS, type StatusColor } from '../blocks/context'
import styles from '../richtext.module.css'

const COLOR_LABEL: Record<StatusColor, RichTextLabel> = { grey: 'color.grey', blue: 'color.blue', green: 'color.green', yellow: 'color.yellow', red: 'color.red', purple: 'color.purple' }

type Props = { onApply: (text: string, color: StatusColor) => void; onClose: () => void }

export function StatusDialog({ onApply, onClose }: Props) {
  const t = useLabels()
  const [text, setText] = useState('')
  const [color, setColor] = useState<StatusColor>('blue')
  const options = STATUS_COLORS.map((value) => ({ value, label: t(COLOR_LABEL[value]) }))
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onClose())}
      title={t('status.title')}
      width={420}
      actions={
        <>
          <Button variant="text" onClick={onClose}>
            {t('cancel')}
          </Button>
          <Button variant="filled" disabled={text.trim().length === 0} onClick={() => onApply(text.trim(), color)}>
            {t('insert')}
          </Button>
        </>
      }
    >
      <div className="grid gap-4 pt-1">
        <TextField label={t('status.text')} value={text} autoFocus onChange={(event) => setText(event.target.value)} />
        <div className="flex items-end gap-4">
          <Select label={t('status.color')} value={color} options={options} onChange={setColor} width={140} />
          <span className={`${styles.status} ${styles[`status_${color}`] ?? ''}`}>{(text.trim() || t('status.sample')).toUpperCase()}</span>
        </div>
      </div>
    </Dialog>
  )
}
