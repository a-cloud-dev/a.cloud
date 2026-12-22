import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Feed, type FeedItem, type FeedProps } from './Feed'

const items = (count: number): FeedItem[] => Array.from({ length: count }, (_, n) => ({ key: `m${n}`, content: <p>{`Message ${n}.`}</p> }))

const render = (props: Partial<FeedProps>) => renderToStaticMarkup(<Feed label="Design" items={items(3)} {...props} />)

const unreadFrom = { key: 'm1', divider: 'New messages', jump: 'Jump to first unread' }

describe('Feed', () => {
  test('a feed of a thousand items draws only the ones in view, starting at the newest', () => {
    const html = render({ items: items(1000), stickToBottom: true })
    expect(html.match(/data-row=/g)?.length).toBeLessThan(60)
    expect(html).toContain('Message 999.')
    expect(html).not.toContain('Message 0.')
  })

  test('a feed that does not stick starts at its first item', () => {
    const html = render({ items: items(1000) })
    expect(html).toContain('Message 0.')
    expect(html).not.toContain('Message 999.')
  })

  test('the first unread message gets a divider', () => {
    const html = render({ unreadFrom })
    expect(html.indexOf('Message 0.')).toBeLessThan(html.indexOf('New messages'))
    expect(html.indexOf('New messages')).toBeLessThan(html.indexOf('Message 1.'))
    expect(html).not.toContain('Jump to first unread')
  })

  test('an unread message that is not loaded yet offers the jump', () => {
    expect(render({ unreadFrom: { ...unreadFrom, key: 'old' }, onUnreadMissing: () => undefined })).toContain('Jump to first unread')
    expect(render({ unreadFrom: { ...unreadFrom, key: 'old' } })).not.toContain('Jump to first unread')
  })

  test('the start of the feed is a button while more can load and a note otherwise', () => {
    expect(render({ start: { text: 'Load earlier' }, onReachStart: () => undefined })).toMatch(/<button[^>]*>(<[^>]*>)*Load earlier/)
    expect(render({ start: { text: 'More on the server' } })).toMatch(/<p[^>]*>More on the server/)
  })
})
