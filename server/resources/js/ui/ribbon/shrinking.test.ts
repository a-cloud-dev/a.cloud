import { expect, test } from 'vitest'
import type { RibbonGroup } from '@a-cloud/ui/ribbon'
import { levelsAfter, shrinkSteps } from './shrinking'

const group = (id: string, shrink: number, gallery = false): RibbonGroup => ({ id, label: id, icon: 'table', shrink, controls: gallery ? [{ kind: 'gallery', id: `${id}-tiles`, label: id, items: [] }] : [] })

test('galleries give room first, then groups fold by their order, ties from the right', () => {
  const steps = shrinkSteps([group('a', 2), group('styles', 1, true), group('b', 0), group('c', 0)])

  expect(steps.map(({ id, to }) => `${id} ${to}`)).toEqual(['styles compact', 'c folded', 'b folded', 'styles folded', 'a folded'])
  expect([...levelsAfter(steps, 2)]).toEqual([
    ['styles', 'compact'],
    ['c', 'folded'],
  ])
})
