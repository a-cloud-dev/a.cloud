import { CopyIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { copyText } from '@/ui/hooks/clipboard'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { IconButton } from '@/ui/Button'

export function CopyButton({ text }: { text: string }) {
  const t = useT()
  const copy = async () => {
    if (await copyText(text)) notify(t('plugin.value.copied'))
    else notifyError(t('plugin.value.failed'))
  }
  return <IconButton small icon={CopyIcon} label={t('plugin.value.copy', { value: text })} onClick={() => void copy()} />
}
