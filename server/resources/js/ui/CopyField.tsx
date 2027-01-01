import { CopyButton } from './CopyButton'
import { TextField } from './Fields'

type Props = { label: string; value: string; copiedLabel?: string }

export function CopyField({ label, value, copiedLabel }: Props) {
  return <TextField label={label} value={value} readOnly onChange={() => undefined} trailing={<CopyButton value={value} copiedLabel={copiedLabel} />} />
}
