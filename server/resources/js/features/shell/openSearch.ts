import { leadToSearch } from '@/ui/hooks/appBar'
import { openOverlay } from './overlayState'

export function openSearch(): void {
  if (!leadToSearch()) openOverlay('palette')
}
