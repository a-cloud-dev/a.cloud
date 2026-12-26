import { useState } from 'react'
import { useT } from '@/i18n'
import { Page } from '@/ui/Page'
import { Empty } from '@/ui/Empty'
import { useNowSeconds } from '@/ui/hooks/useNowSeconds'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { Section } from '@/ui/kit'
import { FilterChips } from '../FilterChips'
import { SearchBox } from '../SearchBox'
import { isFiltering, noFilters, type Filters } from '../filters'
import { filterSuggestions } from './filterSuggestions'
import { FileSuggestions } from './FileSuggestions'
import { FolderSuggestions } from './FolderSuggestions'
import type { FilesHome as Home } from './types'
import { FolderIcon, LayoutGridIcon, ListIcon } from 'lucide-react'

export function FilesHome({ home }: { home: Home }) {
  const t = useT()
  const [filters, setFilters] = useState<Filters>(noFilters)
  const [grid, setGrid] = useState(false)
  const now = useNowSeconds()
  const entries = [...home.folders, ...home.files.map((file) => file.entry)]
  const { folders, files } = filterSuggestions(home, filters, now)
  return (
    <Page title={t('files.home.title')} tab={t('nav.home')}>
      <div>
        <div className="mb-4">
          <SearchBox />
          {entries.length > 0 ? (
            <div className="mt-3">
              <FilterChips flush places entries={entries} filters={filters} onChange={setFilters} />
            </div>
          ) : null}
        </div>
        {entries.length === 0 ? <Empty icon={FolderIcon} title={t('files.home.empty')} /> : (
          <>
            {isFiltering(filters) && folders.length === 0 && files.length === 0 ? (
              <Empty icon={FolderIcon} title={t('files.home.noMatches')} />
            ) : null}
            {folders.length > 0 ? (
              <Section collapsible title={t('files.home.folders')}>
                <FolderSuggestions folders={folders} />
              </Section>
            ) : null}
            {files.length > 0 ? (
              <Section collapsible title={t('files.home.files')} actions={
                <SegmentedControl
                  iconOnly
                  label={t('files.home.view')}
                  items={[
                    { id: 'list', icon: ListIcon, label: t('files.home.list') },
                    { id: 'grid', icon: LayoutGridIcon, label: t('files.home.grid') },
                  ]}
                  value={grid ? 'grid' : 'list'}
                  onChange={(id) => setGrid(id === 'grid')}
                />
              }>
                <FileSuggestions files={files} grid={grid} />
              </Section>
            ) : null}
          </>
        )}
      </div>
    </Page>
  )
}
