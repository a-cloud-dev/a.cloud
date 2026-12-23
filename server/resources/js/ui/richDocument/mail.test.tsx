import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { elsewhere, safeLink } from './addresses'
import { Sheet } from './Sheet'
import type { RichBlock } from './types'

const TEXTS = { hidden: 'Pictures are hidden', show: 'Show pictures', always: 'Always for this sender', cut: 'Too long', quoted: 'Show quoted text' }
const none = () => undefined
const line = (text: string, extra: object = {}, quote = 0): RichBlock => ({ kind: 'paragraph', quote, spans: [{ text, ...extra }] })
const show = (blocks: RichBlock[]) => renderToStaticMarkup(<Sheet theme="light" blocks={blocks} texts={TEXTS} />)

describe('a message of an unknown sender', () => {
  test('quoted text is folded away until the reader opens it', () => {
    const drawn = show([line('My answer'), line('Old words', {}, 1), line('Older words', {}, 2)])
    expect(drawn).toContain('My answer')
    expect(drawn).toContain('Show quoted text')
    expect(drawn).not.toContain('Old words')
  })

  test('a link shows where it really leads when its words name another place', () => {
    const drawn = show([line('www.my-bank.example', { link: 'https://evil.example/login' })])
    expect(drawn).toContain('title="https://evil.example/login"')
    expect(drawn).toContain('[evil.example]')
    expect(elsewhere('Visit example.org', 'https://www.example.org/a')).toBeNull()
    expect(elsewhere('ada@example.org', 'mailto:ada@example.org')).toBeNull()
    expect(elsewhere('https://example.org', 'https://example.org.evil.test')).toBe('example.org.evil.test')
    expect(elsewhere('read more', 'https://example.org')).toBeNull()
    expect(elsewhere('аpple.com', 'https://xn--pple-43d.com')).toBeNull()
  })

  test('only web and mail addresses become links', () => {
    for (const address of ['javascript:x', 'data:text/html,x', 'tel:1', 'file:///a', '//evil.example', '/settings']) expect(safeLink(address)).toBeNull()
    expect(safeLink('mailto:a@example.org')).not.toBeNull()
  })

  test('the reader is told when a message was cut and can allow pictures for the sender', () => {
    const drawn = renderToStaticMarkup(<Sheet theme="light" blocks={[]} cut images={{ count: 1, shown: false, proxy: '' }} onShowRemote={none} onAlwaysShowRemote={none} texts={TEXTS} />)
    expect(drawn).toContain('Too long')
    expect(drawn).toContain('Always for this sender')
  })
})
