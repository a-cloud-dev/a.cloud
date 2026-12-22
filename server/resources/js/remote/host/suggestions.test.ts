import { describe, expect, test } from 'vitest'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import type { Json } from '@a-cloud/ui/protocol'
import { createSession, type Session } from './session.ts'
import { createSearch } from './suggestions.ts'

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }

function page() {
  let tree = emptyTree
  const listeners = new Set<() => void>()
  const sent: [string, Json][] = []
  const show = (found?: object) => {
    tree = applyCommit(tree, { nodes: [[1, 'Page', { title: 'x' }, [], [2]], [2, 'RichText', { label: 'x', value: null, ...(found && { found }) }, ['search'], []]], roots: [1] }, () => true)
    listeners.forEach((listener) => listener())
  }
  const session: Session = {
    ...createSession(plugin),
    node: (id) => tree.nodes.get(id),
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    emit: (_node, name, detail) => sent.push([name, detail]),
  }
  show()
  return { session, show, sent, listeners }
}

const hit = { id: 1, label: 'Pia Nord', text: '@pia' }

describe('suggestions answered by the plugin', () => {
  test('a search waits for the answer to its own question', async () => {
    const { session, show, sent, listeners } = page()
    const asked = createSearch(session, 2)('mention', 'pi')
    show({ kind: 'mention', query: 'p', hits: [] })
    show({ kind: 'mention', query: 'pi', hits: [hit] })

    await expect(asked).resolves.toEqual([hit])
    expect(sent).toEqual([['search', { kind: 'mention', query: 'pi' }]])
    expect(listeners.size).toBe(0)
  })

  test('a newer search ends the older one empty', async () => {
    const { session, show, listeners } = page()
    const search = createSearch(session, 2)
    const older = search('issue', 'a')
    const newer = search('issue', 'ab')
    show({ kind: 'issue', query: 'ab', hits: [hit] })

    await expect(older).resolves.toEqual([])
    await expect(newer).resolves.toEqual([hit])
    expect(listeners.size).toBe(0)
  })
})
