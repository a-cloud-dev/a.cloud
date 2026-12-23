import { useT } from '@/i18n'
import { allowMailPictures, loadMail } from '@/http/mail'
import { MailBody } from '@/ui/MailBody'

export function RemoteMailBody({ plugin, message }: { plugin: string; message: string }) {
  const t = useT()
  const address = { plugin, message }
  const texts = {
    hidden: t('plugin.mail.hidden'),
    show: t('plugin.mail.show'),
    always: t('plugin.mail.always'),
    cut: t('plugin.mail.cut'),
    quoted: t('plugin.mail.quoted'),
    loading: t('plugin.mail.loading'),
    failed: t('plugin.mail.failed'),
  }
  return <MailBody message={message} load={() => loadMail(address)} allow={(forSender) => allowMailPictures(address, forSender)} texts={texts} />
}
