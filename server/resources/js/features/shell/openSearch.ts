import { leadToSearch } from '@/ui/appBar'
import { openOverlay } from './overlayState'

export function openSearch(): void {
  if (!leadToSearch()) openOverlay('palette')
}
