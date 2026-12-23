import { describe, expect, test } from 'vitest'
import { createCompactEngine } from '../engine/compact'
import type { AppBlock } from './appBlocks'

const doc = { type: 'doc', content: [{ type: 'appBlock', attrs: { key: 'children' } }, { type: 'appBlock', attrs: { key: 'gone' } }] }

function shown(blocks: readonly AppBlock[]) {
  const host = document.createElement('div')
  const engine = createCompactEngine(doc, { readOnly: true, label: 'x', lang: 'en', onChange: () => undefined, blocks: () => blocks })
  engine.attach(host)
  return { host, engine }
}

describe('a block of an app in a text', () => {
  test('shows what the app says about its key, and keeps only the key', () => {
    const { host, engine } = shown([{ key: 'children', label: 'Child pages', links: [{ title: 'Winter', href: '/apps/wiki/2', note: 'new' }] }])

    const block = host.querySelector('[data-app-block="children"]')

    expect([block?.textContent, block?.querySelector('a')?.getAttribute('href'), host.querySelector('[data-app-block="gone"]')?.textContent]).toEqual(['Child pagesWinternew', '/apps/wiki/2', 'gone'])
    expect(engine.model().doc.content?.[0]).toMatchObject({ type: 'appBlock', attrs: { key: 'children' } })
  })

  test('includes a text for reading', () => {
    const { host } = shown([{ key: 'children', label: 'Crane days', doc: { type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Mondays only' }] }] } }])

    expect(host.querySelector('[data-app-block="children"] p')?.textContent).toBe('Mondays only')
  })
})
