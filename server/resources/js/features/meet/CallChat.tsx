import { useState, type KeyboardEvent } from 'react'
import { SendIcon } from 'lucide-react'
import { useFormat } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { CALL_LIMITS } from '@/ui/CallRoom'
import { Switch } from '@/ui/Fields'
import { InlineInput } from '@/ui/kit'
import type { CallMessage } from './callState'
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
      <p className="px-4 pb-2 text-xs text-muted-foreground">{t('meet.chat.ephemeral')}</p>
      {host ? (
        <div className="flex items-center justify-between gap-2 px-4 pb-2 text-sm">
          <span>{t('meet.chat.allow')}</span>
          <Switch checked={chatOn} onChange={onToggle} label={t('meet.chat.allow')} />
        </div>
      ) : null}
      <ul className="flex flex-1 flex-col gap-3 overflow-y-auto px-4">
        {messages.map((message) => (
          <li key={message.id} className="flex flex-col gap-0.5">
            <span className="text-xs text-muted-foreground">
              {message.mine ? t('meet.you') : message.name} · {format.dateTime(Math.floor(message.at / 1000))}
            </span>
            <span className="text-sm wrap-anywhere whitespace-pre-wrap [&_a]:text-primary">
              <Body text={message.text} />
            </span>
          </li>
        ))}
      </ul>
      <div className="flex items-end gap-1 py-3 pr-3 pl-4">
        {canSend ? (
          <>
            <InlineInput multiline variant="filled" label={t('meet.chat.write')} placeholder={t('meet.chat.write')} value={draft} onChange={(event) => setDraft(event.target.value.slice(0, CALL_LIMITS.characters))} onKeyDown={keys} />
            <IconButton icon={SendIcon} label={t('meet.chat.send')} onClick={send} />
          </>
        ) : (
          <p className="text-sm text-muted-foreground">{t('meet.chat.off')}</p>
        )}
      </div>
    </>
  )
}
