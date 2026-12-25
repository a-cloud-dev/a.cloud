import { useAppBar, useStripShown, type NavMode, type NavTab } from '@/ui/hooks/appBar'
import { asBottom } from './navFace'
import type { BottomItem } from './BottomNav'

type Given = { declared?: NavMode; planned?: readonly NavTab[]; suite?: readonly BottomItem[]; wide: boolean; phone: boolean; collapsed: boolean }

export function useSideBar({ declared, planned = [], suite, wide, phone, collapsed }: Given) {
  const { nav, file } = useAppBar()
  const mode = file ? 'none' : nav?.mode ?? declared ?? 'side'
  const column = mode !== 'none' && !(mode === 'bare' && planned.length === 0)
  const strip = !phone && mode === 'strip'
  useStripShown(strip && !collapsed)
  const own = [...planned, ...(nav?.tabs ?? [])].map((tab) => asBottom(tab, nav?.press))
  const replaced = phone && mode === 'strip' && suite !== undefined && (!nav || own.length > 0)
  return { column: (wide || strip) && column, strip, bottom: replaced ? own : suite, moved: replaced ? suite : [] }
}
