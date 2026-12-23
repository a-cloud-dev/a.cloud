import { afterEach, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(cleanup)

const section: WireNode = [2, 'Section', { title: 'Sprint 2', hint: '4 issues', facts: [{ kind: 'text', text: '13 of 15' }], actions: [{ id: 'edit', label: 'Edit' }] }, ['action'], []]

describe('the facts of a section', () => {
  test('stand in one line with its buttons', async () => {
    const { container } = await draw([section])
    const beside = container.querySelector('[data-slot="section-beside"]')

    expect(beside?.textContent).toBe('13 of 15Edit')
  })
})
