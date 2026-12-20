import { useRef } from 'react'
import { IconButton } from './Button'
import type { LucideIcon } from './Icon'

type Props = { icon: LucideIcon; label: string; disabled?: boolean; accept?: string; onPick: (file: File) => void }

export function FileButton({ icon, label, disabled, accept, onPick }: Props) {
  const input = useRef<HTMLInputElement>(null)
  return (
    <>
      <input
        ref={input}
        type="file"
        accept={accept}
        hidden
        tabIndex={-1}
        onChange={(event) => {
          const file = event.target.files?.[0]
          event.target.value = ''
          if (file) onPick(file)
        }}
      />
      <IconButton small icon={icon} label={label} disabled={disabled} onClick={() => input.current?.click()} />
    </>
  )
}
