import { useAppLookup } from '@/apps/installed'
import { useT } from '@/i18n'
import type { Sentence } from '@/remote/host/device/sentences'
import { Dialog } from '@/ui/Dialog'
import { signOutAsked, signOutNow } from './signOut'

export { sentencesOf } from '@/remote/host/device/sentences'

export function SignOutQuestion({ said }: { said: Sentence[] }) {
  const t = useT()
  const appOf = useAppLookup()
  const close = () => signOutAsked.set(null)
  const leave = () => {
    close()
    signOutNow()
  }
  return (
    <Dialog onClose={close} title={t('signOut.title')} description={t('signOut.body')} confirm={{ label: t('signOut.confirm'), run: leave, danger: true }}>
      <ul className="flex flex-col gap-3 text-sm">
        {said.map(({ app, sentence }) => (
          <li key={app} className="wrap-anywhere">
            <strong className="font-medium">{appOf(app).name}</strong>: <bdi>{sentence}</bdi>
          </li>
        ))}
      </ul>
    </Dialog>
  )
}
