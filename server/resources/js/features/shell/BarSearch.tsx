import type { ReactNode } from 'react'
import { SearchIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { cn } from '@/ui/cn'
import { BAR_SLOT, slotTarget } from '@/ui/hooks/slot'
import { isApplePlatform } from '@/ui/hooks/platform'
import { openOverlay } from './overlayState'

export function SearchButton({ label }: { label: string }) {
  return (
    <Button variant="field" icon={SearchIcon} align="start" block onClick={() => openOverlay('palette')}>
      <span className="flex-1 truncate text-left">{label}</span>
      <kbd className="font-sans text-xs">{isApplePlatform() ? '⌘K' : 'Ctrl K'}</kbd>
    </Button>
  )
}

export function BarSearch({ open = false, children }: { open?: boolean; children?: ReactNode }) {
  const t = useT()
  return (
    <div className={cn('mx-auto w-full max-w-140 min-w-0 md:flex', open ? 'flex' : 'hidden')}>
      {children ?? (
        <>
          <div ref={slotTarget(BAR_SLOT)} className="peer flex min-w-0 flex-1 empty:hidden" />
          <div className="hidden min-w-0 flex-1 peer-empty:flex">
            <SearchButton label={t('shell.search.everywhere')} />
          </div>
        </>
      )}
    </div>
  )
}
