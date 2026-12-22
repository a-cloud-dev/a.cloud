import { describe, expect, test } from 'vitest'
import { applyCommit, emptyTree, Refused } from '@a-cloud/ui/check'
import type { WireNode } from '@a-cloud/ui/protocol'

const allow = (path: string) => !path.startsWith('//')
const page = (children: (number | string)[]): WireNode => [1, 'Page', { title: 'x' }, [], children]
const apply = (nodes: WireNode[], roots = [1]) => applyCommit(emptyTree, { nodes, roots }, allow)
const wire = (json: string): WireNode => JSON.parse(json)

describe('a commit is refused when anything is unknown', () => {
  test.each<[string, WireNode[]]>([
    ['unknown element', [page([2]), [2, 'script', {}, [], []]]],
    ['prototype name as element', [page([2]), [2, 'constructor', {}, [], []]]],
    ['prototype key as element', [page([2]), [2, '__proto__', {}, [], []]]],
    ['unknown prop', [[1, 'Page', { title: 'x', className: 'fixed' }, [], []]]],
    ['style prop', [[1, 'Page', { title: 'x', style: 'position:fixed' }, [], []]]],
    ['html prop', [[1, 'Page', { title: 'x', dangerouslySetInnerHTML: { __html: '<img onerror=alert(1)>' } }, [], []]]],
    ['__proto__ prop', [wire('[1,"Page",{"title":"x","__proto__":{"a":1}},[],[]]')]],
    ['constructor prop', [wire('[1,"Page",{"title":"x","constructor":1}, [], []]')]],
    ['toString prop', [wire('[1,"Page",{"title":"x","toString":1}, [], []]')]],
    ['wrong type', [[1, 'Page', { title: { a: 1 } }, [], []]]],
    ['unknown event', [[1, 'Page', { title: 'x' }, ['load'], []]]],
    ['prototype event', [[1, 'Page', { title: 'x' }, ['__proto__'], []]]],
    ['missing child', [page([9])]],
    ['child used twice', [page([2, 2]), [2, 'Section', { title: 's' }, [], []]]],
    ['cycle', [page([2]), [2, 'Section', { title: 's' }, [], [2]]]],
    ['text where none is allowed', [page(['hello'])]],
    ['element inside a button', [page([2]), [2, 'Button', {}, [], [3]], [3, 'Section', { title: 's' }, [], []]]],
    ['list item outside a list', [page([2]), [2, 'ListItem', { title: 's' }, [], []]]],
    ['foreign element inside a list', [page([2]), [2, 'List', {}, [], [3]], [3, 'Section', { title: 's' }, [], []]]],
    ['nested page', [page([2]), [2, 'Page', { title: 'y' }, [], []]]],
    ['link leaving the plugin', [page([2]), [2, 'List', {}, [], [3]], [3, 'ListItem', { title: 's', to: '//evil' }, [], []]]],
  ])('%s', (_, nodes) => {
    expect(() => apply(nodes)).toThrow(Refused)
  })

  test('a root that is not a page', () => {
    expect(() => apply([[1, 'Section', { title: 's' }, [], []]])).toThrow(Refused)
  })

  test('more nodes than the limit', () => {
    const ids = Array.from({ length: 5001 }, (_, index) => index + 2)
    expect(() => apply([page(ids), ...ids.map((id): WireNode => [id, 'Section', { title: 's' }, [], []])])).toThrow(Refused)
  })
})

describe('a commit is applied', () => {
  test('markup in text stays text and unreachable nodes are dropped', () => {
    const first = apply([page([2]), [2, 'Section', { title: '<img src=x onerror=alert(1)>' }, [], []]])
    expect(first.nodes.get(2)?.props).toEqual({ title: '<img src=x onerror=alert(1)>' })
    const second = applyCommit(first, { nodes: [page([])], roots: [1] }, allow)
    expect([...second.nodes.keys()]).toEqual([1])
  })

  test('nodes that did not change keep their identity', () => {
    const first = apply([page([2]), [2, 'Section', { title: 's' }, [], []]])
    const second = applyCommit(first, { nodes: [page([2])], roots: [1] }, allow)
    expect(second.nodes.get(2)).toBe(first.nodes.get(2))
  })
})
