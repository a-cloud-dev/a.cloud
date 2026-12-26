import { KIND_OPTIONS, MODIFIED_OPTIONS, type Filters, type KindFilter, type ModifiedFilter } from './filters'

export const COLLECTIONS = ['recent', 'starred', 'shared', 'trash', 'search'] as const
export type Collection = (typeof COLLECTIONS)[number]
export type ViewKind = 'my' | Collection
export type SortKey = 'name' | 'modified' | 'size'
export type SortDir = 'asc' | 'desc'
export type Panel = 'details' | 'versions' | 'comments' | 'activity' | 'access'

export function isPanel(value: string): value is Panel {
  return value === 'details' || value === 'versions' || value === 'comments' || value === 'activity' || value === 'access'
}

export type ViewParams = {
  sort?: SortKey
  dir?: SortDir
  panel?: Panel
  open?: number
  kind?: KindFilter
  people?: number
  modified?: ModifiedFilter
  name?: string
}

export type Sorting = { key: SortKey; dir: SortDir }

function positiveInt(value: string | null): number | undefined {
  const parsed = Number(value)
  return value !== null && Number.isInteger(parsed) && parsed > 0 ? parsed : undefined
}

export function parseParams(url: string): ViewParams {
  const params = new URL(url, 'http://local').searchParams
  const sort = params.get('sort')
  const dir = params.get('dir')
  const panel = params.get('panel')
  return {
    sort: sort === 'name' || sort === 'modified' || sort === 'size' ? sort : undefined,
    dir: dir === 'asc' || dir === 'desc' ? dir : undefined,
    panel: panel !== null && isPanel(panel) ? panel : undefined,
    open: positiveInt(params.get('open')),
    kind: KIND_OPTIONS.find((option) => option === params.get('kind')),
    people: positiveInt(params.get('people')),
    modified: MODIFIED_OPTIONS.find((option) => option === params.get('modified')),
    name: params.get('name') ?? undefined,
  }
}

export function filtersFrom(params: ViewParams): Filters {
  return { kind: params.kind ?? null, owner: params.people ?? null, modified: params.modified ?? null, place: null, name: params.name ?? '' }
}

export function filterParams(filters: Filters): Pick<Record<keyof ViewParams, string | number | null>, 'kind' | 'people' | 'modified' | 'name'> {
  return { kind: filters.kind, people: filters.owner, modified: filters.modified, name: filters.name || null }
}

export function withParams(url: string, changes: Partial<Record<keyof ViewParams, string | number | null>>): string {
  const target = new URL(url, 'http://local')
  for (const [key, value] of Object.entries(changes)) {
    if (value === null || value === undefined) target.searchParams.delete(key)
    else target.searchParams.set(key, String(value))
  }
  return `${target.pathname}${target.search}`
}

export function defaultSorting(view: ViewKind): Sorting {
  if (view === 'recent' || view === 'trash') return { key: 'modified', dir: 'desc' }
  return { key: 'name', dir: 'asc' }
}

export function sortingFrom(view: ViewKind, params: ViewParams): Sorting {
  const base = defaultSorting(view)
  const key = params.sort ?? base.key
  const dir = params.dir ?? (params.sort && params.sort !== base.key ? (key === 'name' ? 'asc' : 'desc') : base.dir)
  return { key, dir }
}

export function nextSorting(current: Sorting, key: SortKey): Sorting {
  if (current.key === key) return { key, dir: current.dir === 'asc' ? 'desc' : 'asc' }
  return { key, dir: key === 'name' ? 'asc' : 'desc' }
}
