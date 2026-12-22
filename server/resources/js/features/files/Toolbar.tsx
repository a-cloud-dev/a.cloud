import type { ReactNode } from 'react'
import { Button, IconButton } from '@/ui/Button'
import { useT } from '@/i18n'
import { Menu } from '@/ui/Menu'
import { SegmentedControl } from '@/ui/SegmentedControl'
import type { SortKey, Sorting } from './viewState'
import { ArrowDownIcon, ArrowUpIcon, InfoIcon, LayoutGridIcon, ListIcon } from 'lucide-react'

type Props = {
  lead: ReactNode
  layout: 'list' | 'grid'
  onLayout: (layout: 'list' | 'grid') => void
  sorting: Sorting
  onSort: (key: SortKey) => void
  panelOpen: boolean
  onTogglePanel: () => void
  extra?: ReactNode
}

export function Toolbar({ lead, layout, onLayout, sorting, onSort, panelOpen, onTogglePanel, extra }: Props) {
  const t = useT()
  const sortLabels: Record<SortKey, string> = { name: t('files.col.name'), modified: t('files.col.modified'), size: t('files.col.size') }
  return (
    <div className="flex min-h-toolbar flex-none items-center gap-2 border-b border-border px-4">
      <div className="min-w-0 flex-1">{lead}</div>
      <div className="flex items-center gap-2">
        {extra}
        <div className={layout === 'grid' ? 'inline-flex' : 'inline-flex sm:hidden'}>
          <Menu
            align="end"
            trigger={
              <Button variant="outlined" compact endIcon={sorting.dir === 'asc' ? ArrowUpIcon : ArrowDownIcon}>
                {sortLabels[sorting.key]}
              </Button>
            }
            entries={(['name', 'modified', 'size'] as const).map((key) => ({ id: key, label: sortLabels[key], checked: sorting.key === key, onSelect: () => onSort(key) }))}
          />
        </div>
        <SegmentedControl
          iconOnly
          label={t('files.layout')}
          value={layout}
          onChange={onLayout}
          items={[
            { id: 'list', icon: ListIcon, label: t('files.layout.list') },
            { id: 'grid', icon: LayoutGridIcon, label: t('files.layout.grid') },
          ]}
        />
        <div className="hidden sm:block">
          <IconButton icon={InfoIcon} aria-pressed={panelOpen} label={t('files.action.details')} tipAlign="end" onClick={onTogglePanel} />
        </div>
      </div>
    </div>
  )
}
