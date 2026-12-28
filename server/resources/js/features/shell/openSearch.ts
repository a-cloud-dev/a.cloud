import { leadToSearch } from '@/ui/appBar'
import { beginSeeking } from '@/ui/typedAhead'
import { openOverlay } from './overlayState'

export function openSearch(): void {
  const isLed = leadToSearch()
  beginSeeking(isLed)
  if (!isLed) openOverlay('palette')
}
