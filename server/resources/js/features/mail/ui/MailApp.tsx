import { Suspense, lazy, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { PenSquareIcon } from 'lucide-react'
import type { MailListView, MailMessageView, MailRuleView, MailSenderView, MailSettingsView, MailThreadView, MailVacationView, MailboxView } from '@/types/api'
import { useFormat } from '@/i18n'
import { useIntent } from '@/features/connect/light'
import { useAppPrimary, useAppSettings } from '@/ui/hooks/appBar'
import { NAV_SLOT, useSlot } from '@/ui/hooks/slot'
import { focusFirst, useKeyMap } from '@/ui/hooks/useHotkeys'
import { blank, forward, fromDraft, reply, signed, type ComposeWords } from '../model/compose'
import { go, mailUrl, neighbour, placeOf } from '../model/nav'
import { useMailT } from '../messages'
import { rowTarget, threadTargets, useMailActions } from '../state/actions'
import { openCompose, useCompose } from '../state/compose'
import { ListPane } from './ListPane'
import { MailNav } from './MailNav'
import { NothingOpen, ReaderPane, type ReaderActions } from './ReaderPane'

const ComposeWindow = lazy(() => import('./ComposeWindow').then((m) => ({ default: m.ComposeWindow })))
const SettingsDialog = lazy(() => import('./SettingsDialog').then((m) => ({ default: m.SettingsDialog })))

type Props = { mailboxes: MailboxView[]; list: MailListView; thread: MailThreadView | null; senders: MailSenderView[]; settings: MailSettingsView; rules: MailRuleView[]; vacation: MailVacationView; labels: string[] }

function useWords(): { words: ComposeWords; when: (message: MailMessageView) => string } {
  const t = useMailT()
  const format = useFormat()
  const words: ComposeWords = {
    replyPrefix: t('mail.prefix.reply'),
    forwardPrefix: t('mail.prefix.forward'),
    wrote: (who, when) => t('mail.quote.wrote', { who, when }),
    forwarded: t('mail.forwarded'),
    labels: { from: t('mail.from'), date: t('mail.date'), subject: t('mail.subject'), to: t('mail.to') },
  }
  return { words, when: (message) => format.dateTime(message.sentAt) }
}

export function MailApp({ mailboxes, list, thread, senders, settings, rules, vacation, labels }: Props) {
  const t = useMailT()
  const navSlot = useSlot(NAV_SLOT)
  const compose = useCompose()
  const [settingsOpen, setSettingsOpen] = useState(false)
  const searchRef = useRef<HTMLInputElement>(null)
  const { words, when } = useWords()
  const open = thread?.threadId ?? null
  const actions = useMailActions(mailboxes, list, open)
  const place = placeOf(list)
  const last = thread?.messages[thread.messages.length - 1] ?? null
  const current = list.rows.find((row) => row.threadId === open) ?? null
  const startBlank = () => openCompose(blank(senders, settings.signature))

  useAppPrimary({ label: t('mail.compose'), icon: PenSquareIcon, disabled: senders.length === 0, run: startBlank })
  useAppSettings(() => setSettingsOpen(true))
  useIntent('mail', (intent) => {
    if (senders.length === 0) return
    const to = (intent.to ?? [])
      .filter((person) => Boolean(person.email))
      .map((person) => (person.name ? `${person.name} <${person.email}>` : (person.email ?? '')))
      .join(', ')
    const cloud = (intent.files ?? []).map(({ id, name }) => ({ id, name }))
    const body = intent.text ? `${intent.text}${signed(settings.signature)}` : signed(settings.signature)
    openCompose({ ...blank(senders, settings.signature), to, subject: intent.subject ?? '', body, cloud })
  })

  const targets = () => (thread ? threadTargets(thread.messages, list.folder) : [])
  const reader: ReaderActions = {
    reply: (message, all) => openCompose(reply(message, senders, all, words, when(message), settings.signature)),
    forward: (message) => openCompose(forward(message, senders, words, when(message), settings.signature)),
    edit: (message) => openCompose(fromDraft(message, senders)),
    star: (message) => void actions.flag([{ mailboxId: message.message.mailboxId, uids: [message.message.uid], threadId: null }], 'flagged', !message.flagged),
    unread: (message) => void actions.flag([{ mailboxId: message.message.mailboxId, uids: [message.message.uid], threadId: null }], 'seen', false),
    archive: () => void actions.move(targets(), actions.archiveTo),
    remove: () => void actions.move(targets(), actions.removal),
    junk: () => void actions.move(targets(), 'junk'),
    back: () => go(mailUrl(place)),
    inbox: actions.archiveTo === 'inbox',
    permanent: actions.removal === 'delete',
    labels,
    labelThread: (name, value) => void actions.label(targets(), name, value),
  }
  const step = (delta: number) => {
    const row = neighbour(list.rows, open, delta)
    if (row) void actions.open(row)
  }
  useKeyMap(
    {
      j: () => step(1),
      k: () => step(-1),
      c: () => senders.length > 0 && startBlank(),
      '/': () => void focusFirst('[role="search"] input'),
      e: () => thread && reader.archive(),
      '#': () => thread && reader.remove(),
      '!': () => thread && reader.junk(),
      r: () => last && reader.reply(last, false),
      a: () => last && reader.reply(last, true),
      f: () => last && reader.forward(last),
      s: () => current && void actions.flag([rowTarget(current, list.folder)], 'flagged', !current.flagged),
      u: () => reader.back(),
    },
    !compose,
  )
  return (
    <>
      {navSlot ? createPortal(<MailNav mailboxes={mailboxes} folder={list.folder} canCompose={senders.length > 0} rules={rules} vacation={vacation} labels={labels} />, navSlot) : null}
      <div className="flex h-full min-h-0">
        <ListPane mailboxes={mailboxes} list={list} openThread={open} actions={actions} searchRef={searchRef} hideOnPhone={thread !== null} />
        {thread ? <ReaderPane thread={thread} actions={reader} /> : <NothingOpen />}
      </div>
      <Suspense fallback={null}>
        {compose ? <ComposeWindow key={compose.init.id} compose={compose} senders={senders} /> : null}
        {settingsOpen ? <SettingsDialog settings={settings} onClose={() => setSettingsOpen(false)} /> : null}
      </Suspense>
    </>
  )
}
