import { useT } from '@/i18n'
import { copyLink, copyText } from '@/ui/hooks/clipboard'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import type { Session } from './session.ts'

export function useCopy(session: Session): (given: string) => Promise<void> {
  const t = useT()
  const copyAddress = async (address: string) => {
    const path = session.link(address)
    if (path !== null && (await copyLink(path))) notify(t('plugin.link.copied'))
    else notifyError(t('plugin.link.failed'))
  }
  const copyValue = async (value: string) => {
    if (await copyText(value)) notify(t('plugin.value.copied'))
    else notifyError(t('plugin.value.failed'))
  }
  return (given) => (given.startsWith('/') ? copyAddress(given) : copyValue(given))
}
