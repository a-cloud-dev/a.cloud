import type { ReactNode } from 'react'
import { SearchIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { BAR_SLOT, slotTarget } from '@/ui/hooks/slot'
import { isApplePlatform } from '@/ui/hooks/platform'
import { openOverlay } from './overlayState'

export function BarSearch({ children }: { children?: ReactNode }) {
  const t = useT()
  return (
    <div className="mx-auto hidden w-full max-w-140 min-w-0 md:flex">
      {children ?? (
        <>
          <div ref={slotTarget(BAR_SLOT)} className="peer flex min-w-0 flex-1 empty:hidden" />
          <div className="hidden min-w-0 flex-1 peer-empty:flex">
            <Button variant="field" icon={SearchIcon} align="start" block onClick={() => openOverlay('palette')}>
              <span className="flex-1 truncate text-left">{t('shell.search.everywhere')}</span>
              <kbd className="font-sans text-xs">{isApplePlatform() ? '⌘K' : 'Ctrl K'}</kbd>
            </Button>
          </div>
        </>
      )}
    </div>
  )
}
