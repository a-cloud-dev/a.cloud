import type { ReactElement } from 'react'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { Avatar } from '@/ui/Avatar'
import type { NavTab } from '@/ui/hooks/appBar'
import type { BottomItem } from './BottomNav'

export function asBottom({ icon, colour, press, ...tab }: NavTab, run?: (id: number) => void): BottomItem {
  const glyph = PLUGIN_ICON_GLYPHS[icon]
  const face: ReactElement | typeof glyph = colour ? <Avatar name={tab.label} color={colour} square size={20} /> : glyph
  return { ...tab, icon: face, onPress: press === undefined ? undefined : () => run?.(press) }
}
