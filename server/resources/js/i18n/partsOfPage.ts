import type { Part } from './index'

const BESIDE: readonly (readonly [RegExp, readonly Part[]])[] = [
  [/^account\//, ['account']],
  [/^admin\//, ['administration']],
  [/^admin\/(App|Store)$/, ['store']],
  [/^admin\/Audit$/, ['trail']],
  [/^admin\/Ai$/, ['assistant']],
  [/^admin\/Search$/, ['finding']],
  [/^admin\/Managers$/, ['managers']],
  [/^admin\/Health$/, ['health']],
  [/^admin\/(Group|Permissions)$/, ['permissions']],
  [/^(home|files)\/Home$/, ['home']],
  [/^search\//, ['results']],
  [/^store\//, ['store']],
  [/^Error$/, ['trouble']],
]

export const textsOf = (page: string): readonly Part[] => BESIDE.flatMap(([which, parts]) => (which.test(page) ? parts : []))
