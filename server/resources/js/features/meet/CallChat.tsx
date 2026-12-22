import { useRef, useState, type KeyboardEvent } from 'react'
import { MessageSquareIcon, SendIcon } from 'lucide-react'
import { useFormat } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { CALL_LIMITS } from '@/ui/CallRoom'
import { cn } from '@/ui/cn'
import { Empty } from '@/ui/Empty'
import { Switch } from '@/ui/Fields'
import { useStickToBottom } from '@/ui/hooks/useStickToBottom'
import { InlineInput } from '@/ui/kit'
import { startsGroup, type CallMessage } from './callState'
import { linkParts } from './chatText'
import { useMeetT } from './messages'

type Props = { messages: CallMessage[]; canSend: boolean; host: boolean; chatOn: boolean; onToggle: (on: boolean) => void; onSend: (text: string) => void }

function Body({ text }: { text: string }) {
  return (
    <>
      {linkParts(text).map((part, index) =>
        part.href ? (
          <a key={index} href={part.href} target="_blank" rel="noopener noreferrer">
            {part.text}
          </a>
        ) : (
          <span key={index}>{part.text}</span>
        ),
      )}
    </>
  )
}

export function CallChat({ messages, canSend, host, chatOn, onToggle, onSend }: Props) {
  const t = useMeetT()
  const format = useFormat()
  const [draft, setDraft] = useState('')
  const list = useRef<HTMLDivElement>(null)
  useStickToBottom(list, messages[messages.length - 1]?.id ?? '')
  const send = () => {
    const text = draft.trim()
    if (!text) return
    onSend(text)
    setDraft('')
  }
  const keys = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return
    event.preventDefault()
    send()
  }
  return (
    <>
      {host ? (
        <div className="flex h-toolbar shrink-0 items-center justify-between gap-2 border-b border-border px-4 text-sm">
          <span>{t('meet.chat.allow')}</span>
          <Switch checked={chatOn} onChange={onToggle} label={t('meet.chat.allow')} />
        </div>
      ) : null}
      <div ref={list} className="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 py-3">
        {messages.length === 0 ? <Empty layout="fill" icon={MessageSquareIcon} title={t('meet.chat.empty')} body={t('meet.chat.ephemeral')} /> : <p className="pb-2 text-center text-xs text-muted-foreground">{t('meet.chat.ephemeral')}</p>}
        <ul className="m-0 flex list-none flex-col p-0">
          {messages.map((message, index) => {
            const first = startsGroup(messages[index - 1], message)
            return (
              <li key={message.id} className={cn('flex max-w-5/6 flex-col gap-1', message.mine ? 'items-end self-end' : 'items-start self-start', first ? 'pt-3' : 'pt-1')}>
                {first ? (
                  <span className="flex gap-1.5 text-xs text-muted-foreground">
                    <span className="font-medium text-foreground">{message.mine ? t('meet.you') : message.name}</span>
                    {format.modified(Math.floor(message.at / 1000))}
                  </span>
                ) : null}
                <span className={cn('rounded-lg px-3 py-1.5 text-base wrap-anywhere whitespace-pre-wrap [&_a]:text-primary [&_a]:underline', message.mine ? 'bg-selected text-selected-foreground' : 'bg-muted')}>
                  <Body text={message.text} />
                </span>
              </li>
            )
          })}
        </ul>
      </div>
      <div className="shrink-0 border-t border-border p-3">
        {canSend ? (
          <div className="flex items-end gap-1">
            <InlineInput multiline autoFocus className="max-h-40 flex-1 overflow-y-auto" label={t('meet.chat.write')} placeholder={t('meet.chat.write')} value={draft} onChange={(event) => setDraft(event.target.value.slice(0, CALL_LIMITS.characters))} onKeyDown={keys} />
            <IconButton icon={SendIcon} label={t('meet.chat.send')} disabled={draft.trim() === ''} onClick={send} />
          </div>
        ) : (
          <p className="text-sm text-muted-foreground">{t('meet.chat.off')}</p>
        )}
      </div>
    </>
  )
}
