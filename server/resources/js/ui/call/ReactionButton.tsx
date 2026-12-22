import { useState } from 'react'
import { SmileIcon } from 'lucide-react'
import { Button } from '../Button'
import { CALL_REACTIONS } from '../hooks/liveSnapshot'
import { Popover } from '../Popover'
import { BarButton, type BarSize } from './BarButton'

export function ReactionRow({ label, onPick }: { label: string; onPick: (emoji: string) => void }) {
  return (
    <div className="flex items-center gap-0.5" role="group" aria-label={label}>
      {CALL_REACTIONS.map((emoji) => (
        <Button key={emoji} variant="text" compact aria-label={emoji} className="size-9 p-0 text-lg" onClick={() => onPick(emoji)}>
          {emoji}
        </Button>
      ))}
    </div>
  )
}

type Props = { label: string; text: string; size: BarSize; disabled: boolean; onPick: (emoji: string) => void }

export function ReactionButton({ label, text, size, disabled, onPick }: Props) {
  const [open, setOpen] = useState(false)
  return (
    <Popover
      open={open}
      onOpenChange={setOpen}
      side={size === 'labelled' ? 'bottom' : 'top'}
      align="center"
      label={label}
      className="p-1"
      trigger={
        <span className="inline-flex">
          <BarButton icon={SmileIcon} label={label} text={text} size={size} pressed={open} tone={open ? 'active' : 'neutral'} disabled={disabled} />
        </span>
      }
    >
      <ReactionRow
        label={label}
        onPick={(emoji) => {
          onPick(emoji)
          setOpen(false)
        }}
      />
    </Popover>
  )
}
