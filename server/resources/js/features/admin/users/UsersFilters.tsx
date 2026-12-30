import type { GroupView, UserFilterView } from '@/types/api'
import { useT } from '@/i18n'
import { useShowsPosition } from '@/http/useShowsPosition'
import { Button } from '@/ui/Button'
import { FilterChip } from '@/ui/kit'
import { isActive, NO_FILTERS } from './usersQuery'
import { XIcon } from 'lucide-react'

type Props = { filters: UserFilterView; groups: GroupView[]; departments: string[]; onChange: (next: UserFilterView) => void }

export function UsersFilters({ filters, groups, departments, onChange }: Props) {
  const t = useT()
  const showsPosition = useShowsPosition()
  const set = (patch: Partial<UserFilterView>) => onChange({ ...filters, ...patch })
  const roleLabel = filters.role === 'admin' ? t('admin.users.admin') : filters.role === 'member' ? t('admin.users.member') : null
  const statusLabel = filters.status === 'active' ? t('admin.users.filter.active') : filters.status === 'disabled' ? t('admin.users.filter.disabled') : null
  const factorLabel = filters.factor === 'yes' ? t('admin.users.filter.yes') : filters.factor === 'no' ? t('admin.users.filter.no') : null
  const groupLabel = groups.find((group) => group.id === filters.group)?.name ?? null
  return (
    <>
      <FilterChip
        label={t('admin.users.filter.role')}
        value={roleLabel}
        onClear={() => set({ role: '' })}
        entries={[
          { id: 'admin', label: t('admin.users.admin'), onSelect: () => set({ role: 'admin' }) },
          { id: 'member', label: t('admin.users.member'), onSelect: () => set({ role: 'member' }) },
        ]}
      />
      <FilterChip
        label={t('admin.users.filter.status')}
        value={statusLabel}
        onClear={() => set({ status: '' })}
        entries={[
          { id: 'active', label: t('admin.users.filter.active'), onSelect: () => set({ status: 'active' }) },
          { id: 'disabled', label: t('admin.users.filter.disabled'), onSelect: () => set({ status: 'disabled' }) },
        ]}
      />
      <FilterChip
        label={t('admin.users.filter.group')}
        value={groupLabel}
        onClear={() => set({ group: null })}
        entries={groups.map((group) => ({ id: String(group.id), label: group.name, onSelect: () => set({ group: group.id }) }))}
      />
      {showsPosition && (departments.length > 0 || filters.department !== '') ? (
        <FilterChip
          label={t('person.department')}
          value={filters.department || null}
          onClear={() => set({ department: '' })}
          entries={departments.map((department) => ({ id: department, label: department, onSelect: () => set({ department }) }))}
        />
      ) : null}
      <FilterChip
        label={t('admin.users.filter.factor')}
        value={factorLabel}
        onClear={() => set({ factor: '' })}
        entries={[
          { id: 'yes', label: t('admin.users.filter.yes'), onSelect: () => set({ factor: 'yes' }) },
          { id: 'no', label: t('admin.users.filter.no'), onSelect: () => set({ factor: 'no' }) },
        ]}
      />
      {isActive(filters) ? (
        <Button variant="quiet" compact icon={XIcon} onClick={() => onChange(NO_FILTERS)}>
          {t('admin.users.filter.clear')}
        </Button>
      ) : null}
    </>
  )
}
