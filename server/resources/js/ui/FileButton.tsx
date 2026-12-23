import { useRef } from 'react'
import { Button, IconButton } from './Button'
import { FilePicker } from './FilePicker'
import type { LucideIcon } from './Icon'

type Props = { icon: LucideIcon; label: string; accept?: string; disabled?: boolean; variant?: 'icon' | 'outlined'; onPick: (file: File) => void }

export function FileButton({ icon, label, accept, disabled, variant = 'outlined', onPick }: Props) {
  const input = useRef<HTMLInputElement>(null)
  const open = () => input.current?.click()
  return (
    <>
      <FilePicker ref={input} accept={accept} onFiles={(files) => files[0] && onPick(files[0])} />
      {variant === 'icon' ? (
        <IconButton small icon={icon} label={label} disabled={disabled} onClick={open} />
      ) : (
        <Button variant="outlined" icon={icon} disabled={disabled} onClick={open}>
          {label}
        </Button>
      )}
    </>
  )
}
