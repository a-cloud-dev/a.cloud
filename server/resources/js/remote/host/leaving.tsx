import { useT } from '@/i18n'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { usePage } from '@inertiajs/react'
import type { PendingVisit } from '@inertiajs/core'
import { isOwnVisit } from '@/ui/dom/ownVisits'
import type { Session } from './session.ts'
import { keptWindow, unsavedIn } from './kept.ts'
import { useLeaving } from './useLeaving.ts'
import { holdsPageWords, holdsWords, useHoldsWords } from './words.ts'

type Props = { asks: (url: URL) => boolean; name?: string; onDiscard: () => void }

function Question({ name, onLeave, onStay }: { name?: string; onLeave: () => void; onStay: () => void }) {
  const t = useT()
  return <ConfirmDialog title={t('plugin.dock.leave.title')} description={name === undefined ? t('plugin.dock.leave.kept') : t('plugin.dock.leave.body', { name })} confirmLabel={t('plugin.dock.leave.confirm')} onConfirm={onLeave} onCancel={onStay} />
}

export function LeaveGuard({ asks, name, onDiscard }: Props) {
  const { asked, stay, leave } = useLeaving({ visit: ({ prefetch, url }) => !prefetch && asks(url), closing: () => true, back: () => false })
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

export function wouldLose(session: Session): boolean {
  const { tree } = session.state()
  const nodes = [...tree.nodes.values()]
  const isUnsaved = nodes.some((node) => node.type === 'Page' && (node.props.unsaved === true || (node.props.unsaved === false && session.typing())))
  return isUnsaved || losesWords(session) || (unsavedIn(tree) && !keptWindow(tree))
}

const SIGN_OUT = '/logout'

const samePage = (url: URL, here: string): boolean => `${url.pathname}${url.search}` === here

const leaves = ({ method, url, only, prefetch }: PendingVisit, here: string): boolean =>
  !prefetch && !isOwnVisit() && (url.pathname === SIGN_OUT || (method === 'get' && only.length === 0 && !samePage(url, here)))

function AskingGuard({ session, unsaved }: Page) {
  const here = usePage().url
  const loses = () => losesWords(session) || (unsaved !== undefined && (unsaved || session.typing()))
  const { asked, stay, leave } = useLeaving({ visit: (visit) => leaves(visit, here) && loses(), closing: loses, back: (url) => !samePage(url, here) && loses(), departures: session.departures })
  return asked ? <Question name={session.plugin.name} onLeave={leave} onStay={stay} /> : null
}
