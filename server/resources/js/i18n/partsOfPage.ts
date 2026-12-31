import type { Part } from './index'

const BESIDE: readonly (readonly [RegExp, readonly Part[]])[] = [
  [/^account\//, ['account']],
  [/^admin\//, ['administration', 'store']],
  [/^admin\/Managers$/, ['managers']],
  [/^store\//, ['store']],
  [/^Error$/, ['trouble']],
]

export const textsOf = (page: string): readonly Part[] => BESIDE.flatMap(([which, parts]) => (which.test(page) ? parts : []))
