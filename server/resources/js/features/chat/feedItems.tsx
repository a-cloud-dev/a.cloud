import type { ChatMessage } from '@/types/api'
import type { FeedItem } from '@/ui/Feed'
import { dayText } from './clock'
import { MessageRow } from './Message'
import type { ChatTranslator } from './messages'
import { timelineRows } from './model/group'

export function feedItems(messages: readonly ChatMessage[], firstUnread: string | null, now: number, t: ChatTranslator): FeedItem[] {
  return timelineRows(messages, firstUnread).map((row) => (row.kind === 'day' ? { key: row.key, divider: dayText(row.at, now, t) } : { key: row.key, content: <MessageRow message={row.message} first={row.first} /> }))
}
