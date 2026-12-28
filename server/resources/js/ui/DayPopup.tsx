import { useState, type ReactElement } from 'react'
import { useT } from '@/i18n'
import { Button } from './Button'
import { MonthPicker } from './MonthPicker'
import { Popover } from './Popover'

type Props = { label: string; trigger: ReactElement; value: string | null; onChoose: (day: string | null) => void }

export function DayPopup({ label, trigger, value, onChoose }: Props) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const choose = (day: string | null) => {
    setOpen(false)
    onChoose(day)
  }
  return (
    <Popover trigger={trigger} open={open} onOpenChange={setOpen} label={label} padding="roomy">
      <div className="w-56 pointer-coarse:w-70">
        <MonthPicker label={label} value={value} takesFocus onChange={choose} />
        {value === null ? null : (
          <div className="mt-2 flex justify-end border-t border-border pt-2">
            <Button variant="text" onClick={() => choose(null)}>
              {t('plugin.date.none')}
            </Button>
          </div>
        )}
      </div>
    </Popover>
  )
}
