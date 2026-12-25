import { useT } from '@/i18n'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { usePage } from '@inertiajs/react'
import { useLeaveGuard } from '@/remote/host/useLeaveGuard'
import { useUnsavedPage } from '@/remote/host/useUnsavedPage'
import type { Session } from './session.ts'
import { keptWindow } from './kept.ts'
import { holdsPageWords, holdsWords, useHoldsWords } from './words.ts'

type Props = { asks: (url: URL) => boolean; name?: string; onDiscard: () => void }

function Question({ name, onLeave, onStay }: { name?: string; onLeave: () => void; onStay: () => void }) {
  const t = useT()
  return <ConfirmDialog title={t('plugin.dock.leave.title')} description={name === undefined ? t('plugin.dock.leave.kept') : t('plugin.dock.leave.body', { name })} confirmLabel={t('plugin.dock.leave.confirm')} cancelLabel={t('common.cancel')} onConfirm={onLeave} onCancel={onStay} />
}

export function LeaveGuard({ asks, name, onDiscard }: Props) {
  const { asked, stay, leave } = useLeaveGuard(asks)
  if (!asked) return null
  const discard = () => {
    leave()
    onDiscard()
  }
  return <Question name={name} onLeave={discard} onStay={stay} />
}

type Page = { session: Session; unsaved: boolean | undefined }

export function PageGuard({ session, unsaved }: Page) {
  const isWritten = useHoldsWords(session)
  return isWritten || unsaved !== undefined ? <AskingGuard session={session} unsaved={unsaved} /> : null
}

const losesWords = (session: Session): boolean => holdsPageWords(session) || (holdsWords(session) && !keptWindow(session.state().tree))

function AskingGuard({ session, unsaved }: Page) {
  const { asked, stay, leave } = useUnsavedPage(usePage().url, () => losesWords(session) || (unsaved !== undefined && (unsaved || session.typing())))
  return asked ? <Question name={session.plugin.name} onLeave={leave} onStay={stay} /> : null
}
