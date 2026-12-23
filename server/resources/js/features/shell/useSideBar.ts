import { useAppBar, useStripShown, type NavTab } from '@/ui/hooks/appBar'
import { useNavMode } from '@/ui/hooks/useNavMode'
import { asBottom } from './navFace'
import type { BottomItem } from './BottomNav'

type Given = { app: string; planned?: readonly NavTab[]; suite?: readonly BottomItem[]; wide: boolean; phone: boolean; collapsed: boolean }

export function useSideBar({ app, planned = [], suite, wide, phone, collapsed }: Given) {
  const { nav } = useAppBar()
  const mode = useNavMode(app.startsWith('plugin:') ? app : null, nav?.mode)
  const column = mode !== 'none' && !(mode === 'bare' && planned.length === 0)
  const strip = wide && mode === 'strip'
  useStripShown(strip && !collapsed)
  const own = [...planned, ...(nav?.tabs ?? [])].map(asBottom)
  const replaced = phone && mode === 'strip' && suite !== undefined && (!nav || own.length > 0)
  return { column: wide && column, strip, bottom: replaced ? own : suite, moved: replaced ? suite : [] }
}
