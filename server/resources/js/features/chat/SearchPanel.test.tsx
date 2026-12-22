import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import type { ChatRoomDetail, ChatSearchHit } from '@/types/api'
import { chatTranslator } from './messages'
import { SearchPanel } from './SearchPanel'

const t = chatTranslator('en')

function roomWith(hits: ChatSearchHit[]): ChatRoomDetail {
  return { id: '!r', name: 'Design', topic: '', kind: 'group', encrypted: false, canSend: true, canInvite: true, avatar: null, notifications: 'all', canManage: false, members: [], messages: [], hasMore: false, window: 80, thread: null, typing: [], seenBy: [], firstUnread: null, call: { available: false, active: false, code: null }, hits }
}

function render(term: string, hits: ChatSearchHit[]): string {
  return renderToStaticMarkup(<SearchPanel room={roomWith(hits)} term={term} t={t} onTerm={() => undefined} onReveal={() => undefined} onClose={() => undefined} />)
}

describe('SearchPanel', () => {
  test('a term shorter than two characters shows the hint and no results', () => {
    const html = render('a', [{ id: '$1', senderName: 'Bob', body: 'a thing', at: 1_700_000_000_000 }])
    expect(html).toContain('Type at least 2 characters.')
    expect(html).not.toContain('data-hit')
  })

  test('a term without hits says that no messages were found', () => {
    expect(render('zzz', [])).toContain('No messages found')
  })

  test('hits show the sender and the term highlighted', () => {
    const html = render('spacing', [{ id: '$1', senderName: 'Bob', body: 'Review the spacing of item 3', at: 1_700_000_000_000 }])
    expect(html).toContain('data-hit')
    expect(html).toContain('Bob')
    expect(html).toContain('<mark')
    expect(html).toContain('>spacing</mark>')
  })
})
