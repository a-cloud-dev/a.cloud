import { useState } from 'react'
import { MessageSquareReplyIcon } from 'lucide-react'
import type { ChatMessage } from '@/types/api'
import { PersonMenu } from '@/features/connect/light'
import { Avatar } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { ReactionChip } from '@/ui/ReactionChip'
import { cn } from '@/ui/cn'
import { chatActions } from './actions'
import { timeText } from './clock'
import { useMessageContext } from './context'
import { MessageActions } from './MessageActions'
import { MessageBody } from './MessageBody'
import { stateText } from './model/stateText'
import { orderReactions, reactionNames } from './model/reactions'

function Quote({ message }: { message: ChatMessage }) {
  if (!message.replyTo) return null
  return (
    <div className="mb-0.5 flex min-w-0 items-center gap-1.5 border-l-2 border-border pl-2 text-sm text-muted-foreground">
      <span className="shrink-0 font-medium">{message.replyTo.senderName}</span>
      <span className="truncate">{message.replyTo.body}</span>
    </div>
  )
}

function Reactions({ message }: { message: ChatMessage }) {
  const { t, roomId, canSend } = useMessageContext()
  if (message.reactions.length === 0 || message.redacted) return null
  return (
    <div className="mt-1 flex flex-wrap gap-1">
      {orderReactions(message.reactions).map((reaction) => (
        <ReactionChip
          key={reaction.key}
          emoji={reaction.key}
          count={reaction.count}
          mine={reaction.mine}
          title={t('chat.reactionTitle', { names: reactionNames(reaction, t('chat.you')), key: reaction.key })}
          onToggle={() => (canSend ? chatActions.react(roomId, message.id, { key: reaction.key }) : undefined)}
        />
      ))}
    </div>
  )
}

function Replies({ message }: { message: ChatMessage }) {
  const { t, roomId, threadRoot } = useMessageContext()
  if (threadRoot !== null || message.threadReplies === 0) return null
  return (
    <div className="mt-0.5">
      <Button variant="text" compact icon={MessageSquareReplyIcon} className="-ml-2 text-primary" onClick={() => chatActions.openThread(roomId, message.id)}>
        {t.plural('chat.replies', message.threadReplies)}
      </Button>
    </div>
  )
}

function StateRow({ message }: { message: ChatMessage }) {
  const { t } = useMessageContext()
  return (
    <p data-message={message.id} className="px-4 py-0.5 text-center text-sm text-subtle">
      {stateText(message.body, message.senderName, t)}
    </p>
  )
}

function Line({ message, first }: { message: ChatMessage; first: boolean }) {
  const { t, members } = useMessageContext()
  const [near, setNear] = useState(false)
  if (message.kind === 'state') return <StateRow message={message} />
  const sender = members.find((member) => member.name === message.senderName)
  return (
    <div data-message={message.id} onPointerEnter={() => setNear(true)} onFocus={() => setNear(true)} data-mention={message.mentionsMe || undefined} className={cn('group/message relative flex gap-3 px-4 py-0.5 hover:bg-sidebar', message.mentionsMe && 'bg-selected hover:bg-selected')}>
      <div className="w-8 shrink-0 pt-0.5">{first ? <Avatar name={message.senderName} size={32} /> : null}</div>
      <div className="min-w-0 flex-1">
        {first ? (
          <div className="flex items-baseline gap-2">
            {message.own ? (
              <span className="text-base font-semibold text-foreground">{t('chat.you')}</span>
            ) : (
              <PersonMenu person={{ name: message.senderName, username: sender?.username }}>
                <span className="text-base font-semibold text-foreground">{message.senderName}</span>
              </PersonMenu>
            )}
            <time className="text-xs text-subtle">{timeText(message.at, t.locale)}</time>
          </div>
        ) : null}
        <Quote message={message} />
        <MessageBody message={message} />
        {message.edited && !message.redacted ? <span className="text-xs text-subtle">{t('chat.edited')}</span> : null}
        <Reactions message={message} />
        <Replies message={message} />
      </div>
      {near ? <MessageActions message={message} /> : null}
    </div>
  )
}

export function MessageRow({ message, first }: { message: ChatMessage; first: boolean }) {
  return (
    <div className={cn('flex flex-col', first && 'pt-2')}>
      <Line message={message} first={first} />
    </div>
  )
}
