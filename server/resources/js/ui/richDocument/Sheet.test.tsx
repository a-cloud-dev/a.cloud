import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { BlockList } from './BlockList'
import { SURFACE } from './contrast'
import type { BlockEnv } from './env'
import { Sheet } from './Sheet'
import type { RichBlock, RichImages } from './types'

const LIGHT: BlockEnv = { theme: 'light', background: SURFACE.light, proxy: null }
const DARK: BlockEnv = { theme: 'dark', background: SURFACE.dark, proxy: null }
const TEXTS = { hidden: 'Pictures are hidden', show: 'Show pictures', cut: 'Too long' }
const PROXY = '/mail/messages/1/2/remote'
const none = () => undefined

function show(blocks: RichBlock[], images?: RichImages): string {
  return renderToStaticMarkup(<Sheet theme="light" blocks={blocks} images={images} onShowRemote={none} texts={TEXTS} />)
}

function draw(blocks: RichBlock[], env: BlockEnv): string {
  return renderToStaticMarkup(<BlockList blocks={blocks} env={env} />)
}

const line = (text: string, extra: object = {}): RichBlock => ({ kind: 'paragraph', spans: [{ text, ...extra }] })
const picture = (image: object): RichBlock => ({ kind: 'image', image: { alt: 'Banner', ...image } })
const BANNER = picture({ remote: 'https://cdn.example/banner.png?a=1&b=2', width: 600 })

function nested(depth: number, text: string): RichBlock {
  let block = line(text)
  for (let level = 0; level < depth; level += 1) block = { kind: 'table', table: { rows: [[{ blocks: [block] }]] } }
  return block
}

describe('pictures', () => {
  test('a picture on the web shows its description until the reader allows it', () => {
    const held = show([BANNER], { count: 1, shown: false, proxy: PROXY })
    expect(held).not.toContain('<img')
    expect(held).toContain('Banner')
    expect(held).toContain('Show pictures')
    const allowed = show([BANNER], { count: 1, shown: true, proxy: PROXY })
    expect(allowed).toContain('/mail/messages/1/2/remote?src=')
    expect(allowed).not.toContain('src="https://cdn.example')
    expect(allowed).toContain('referrerPolicy="no-referrer"')
    expect(allowed).not.toContain('Show pictures')
  })

  test('a picture is only ever loaded from this site', () => {
    for (const local of ['https://t.example/p.gif', '//t.example/p.gif', '/\\t.example/p.gif', 'data:text/html,<b>x</b>', 'javascript:alert(3)']) expect(show([picture({ local })])).not.toContain('<img')
    for (const proxy of ['https://t.example/', '//t.example/', '/\\t.example']) expect(show([BANNER], { count: 1, shown: true, proxy })).not.toContain('<img')
    expect(show([picture({ remote: 'javascript:alert(3)' })], { count: 1, shown: true, proxy: PROXY })).not.toContain('<img')
    expect(show([picture({ local: '/mail/messages/1/2/attachments/0?inline=1' })])).toContain('<img src="/mail/messages/1/2/attachments/0?inline=1"')
  })
})

describe('links and text', () => {
  test('links open in a new tab without giving the sender the opener or the referrer', () => {
    const html = show([line('read on', { link: 'https://ok.example/read' })])
    expect(html).toContain('target="_blank"')
    expect(html).toContain('rel="noopener noreferrer nofollow"')
    expect(html).toContain('referrerPolicy="no-referrer"')
  })

  test('an address that runs code or acts on this site is shown as plain text', () => {
    for (const link of ['javascript:alert(2)', ' JaVaScRiPt:alert(2)', 'java\nscript:alert(2)', 'data:text/html,<b>x</b>', 'vbscript:x', 'file:///etc/passwd', '/logout', '//evil.example']) {
      const html = show([line('press me', { link }), picture({ link })])
      expect(html).not.toContain('href')
      expect(html).toContain('press me')
    }
  })

  test('markup in the text stays text', () => {
    const html = show([line('<script>alert(1)</script><img src=x onerror=alert(1)>')])
    expect(html).not.toContain('<script')
    expect(html).not.toContain('<img')
    expect(html).toContain('&lt;script&gt;')
  })
})

describe('contrast', () => {
  test('a dark sender colour stays on the light page and is replaced on the dark page', () => {
    const text = line('Quiet text', { color: '#222222' })
    expect(draw([text], LIGHT)).toContain('color:#222222')
    expect(draw([text], DARK)).not.toContain('color:#222222')
  })

  test('a white cell loses its background on the dark page so its text stays readable', () => {
    const table: RichBlock = { kind: 'table', table: { rows: [[{ blocks: [line('Offer', { color: '#111111' })], background: '#ffffff' }]], layout: true } }
    expect(draw([table], DARK)).not.toContain('background-color:#ffffff')
    expect(draw([table], DARK)).not.toContain('color:#111111')
    expect(draw([table], LIGHT)).toContain('background-color:#ffffff')
  })

  test('a colour that is more than a colour is dropped', () => {
    const html = show([line('x', { color: 'red;background:url(https://t.example)', background: 'url(https://t.example/p.gif)' })])
    expect(html).not.toContain('t.example')
  })
})

describe('limits', () => {
  test('tables nested without end keep their text and stop nesting', () => {
    const html = show([nested(5000, 'deep')])
    expect(html).toContain('deep')
    expect(html.match(/<table/g)).toHaveLength(20)
  })

  test('a document that is too long is cut and says so', () => {
    const html = show([line('x'.repeat(3 * 1024 * 1024)), line('after')])
    expect(html.length).toBeLessThan(2.2 * 1024 * 1024)
    expect(html).toContain('Too long')
    expect(html).not.toContain('after')
    expect(show([line('short')])).not.toContain('Too long')
  })

  test('a cell cannot span more columns than a table may have', () => {
    expect(show([{ kind: 'table', table: { rows: [[{ blocks: [line('a')], colspan: 60000, rowspan: 60000 }]] } }])).toContain('colSpan="64" rowSpan="200"')
  })
})
