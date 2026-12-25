import { useCommitting, type Moving } from './hooks/useCommitting'
import { InlineInput } from './kit/InlineInput'

type Props = {
  label: string
  value: string
  onCommit: (text: string) => void
  onEnter?: Moving
  readOnly?: boolean
  disabled?: boolean
  multiline?: boolean
  wrap?: boolean
  placeholder?: string
  variant?: 'plain' | 'title'
  autoFocus?: boolean
  type?: 'text' | 'email' | 'tel' | 'url'
  maxLength?: number
  align?: 'left' | 'right'
  className?: string
}

export function CommitInput({ label, value, onCommit, onEnter, readOnly, disabled, multiline, wrap, placeholder = '\u2014', variant = 'plain', autoFocus, type, maxLength, align, className }: Props) {
  const { round, ...committing } = useCommitting({ value, multiline: multiline && !wrap, onCommit, onEnter })
  return (
    <InlineInput
      variant={variant}
      align={align}
      className={className}
      width="100%"
      label={label}
      placeholder={placeholder}
      key={round}
      readOnly={readOnly}
      disabled={disabled}
      multiline={multiline || wrap}
      autoFocus={autoFocus}
      inputProps={type || maxLength ? { type, maxLength } : undefined}
      {...committing}
    />
  )
}
