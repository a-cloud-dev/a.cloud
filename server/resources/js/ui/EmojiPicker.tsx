import { useState } from 'react'
import { IconButton } from './Button'
import type { LucideIcon } from './Icon'
import { Popover } from './Popover'
import { SmileIcon } from 'lucide-react'

export const EMOJIS = ['👍', '👎', '❤️', '😂', '😮', '😢', '🎉', '🙏', '👏', '🔥', '✅', '👀', '🚀', '💡', '😊', '😉', '🤔', '😅', '🙌', '💪', '👌', '🤝', '⭐', '❌'] as const

type Props = { label: string; icon?: LucideIcon; small?: boolean; onPick: (emoji: string) => void }

export function EmojiPicker({ label, icon = SmileIcon, small, onPick }: Props) {
  const [open, setOpen] = useState(false)
  return (
    <Popover open={open} onOpenChange={setOpen} align="end" padding="list" label={label} trigger={<IconButton icon={icon} label={label} small={small} />}>
        <div role="menu" aria-label={label} className="grid grid-cols-6 gap-0.5">
          {EMOJIS.map((emoji) => (
            <button
              key={emoji}
              type="button"
              role="menuitem"
              aria-label={emoji}
              onClick={() => {
                onPick(emoji)
                setOpen(false)
              }}
              className="flex size-control cursor-pointer items-center justify-center rounded-md text-md outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40"
            >
              {emoji}
            </button>
          ))}
        </div>
    </Popover>
  )
}
