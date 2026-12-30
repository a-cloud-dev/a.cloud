import { router } from '@inertiajs/react'
import type { UserFilterView } from '@/types/api'

type UsersQuery = { q: string; offset: number; filters: UserFilterView }

const ROLES = ['admin', 'member'] as const
const STATUSES = ['active', 'disabled'] as const
const FACTORS = ['yes', 'no'] as const

export const NO_FILTERS: UserFilterView = { role: '', status: '', group: null, factor: '', department: '' }

export function isActive(filters: UserFilterView): boolean {
  return filters.role !== '' || filters.status !== '' || filters.group !== null || filters.factor !== '' || filters.department !== ''
}

export function visitUsers(query: UsersQuery): void {
  const { filters } = query
  router.get(
    '/admin/users',
    {
      q: query.q || undefined,
      offset: query.offset || undefined,
      role: ROLES.find((value) => value === filters.role),
      status: STATUSES.find((value) => value === filters.status),
      group: filters.group ?? undefined,
      factor: FACTORS.find((value) => value === filters.factor),
      department: filters.department || undefined,
    },
    { preserveState: true, preserveScroll: true, replace: true, only: ['users', 'query', 'offset', 'hasMore', 'filters'] },
  )
}
