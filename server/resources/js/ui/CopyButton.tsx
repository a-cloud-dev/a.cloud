import { CopyIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from './Button'
import { copyText } from './dom/clipboard'
import { notify, notifyError } from './dom/snackbar'

type Props = { value: string; label?: string; copiedLabel?: string; small?: boolean }

export function CopyButton({ value, label, copiedLabel, small }: Props) {
  const t = useT()
  const copy = async () => ((await copyText(value)) ? notify(copiedLabel ?? t('common.copied')) : notifyError(t('error.generic')))
  return <IconButton small={small} icon={CopyIcon} label={label ?? t('common.copy')} onClick={copy} />
}
