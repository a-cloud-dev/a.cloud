import { useT } from '@/i18n'
import { CopyIcon } from 'lucide-react'
import { TextField } from './Fields'
import { IconButton } from './Button'
import { copyText } from './dom/clipboard'
import { notify, notifyError } from './dom/snackbar'

type Props = { label: string; value: string; copyLabel?: string; copiedLabel?: string; failedLabel?: string }

export function CopyField({ label, value, copyLabel, copiedLabel, failedLabel }: Props) {
  const t = useT()
  return (
    <TextField
      label={label}
      value={value}
      readOnly
      onChange={() => undefined}
      trailing={<IconButton icon={CopyIcon} label={copyLabel ?? t('common.copy')} onClick={() => copyText(value).then((ok) => (ok ? notify(copiedLabel ?? t('common.copied')) : notifyError(failedLabel ?? t('error.generic'))))} />}
    />
  )
}
