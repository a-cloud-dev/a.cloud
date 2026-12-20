import { PluginLogo } from '@/apps/icons'
import type { PluginCatalogItemView } from '@/types/api'
import { Frame } from '@/ui/Box'

export function PluginBrand({ item, large = false }: { item: PluginCatalogItemView; large?: boolean }) {
  return (
    <Frame className={large ? 'flex size-16 shrink-0 items-center justify-center' : 'flex size-10 shrink-0 items-center justify-center'}>
      <PluginLogo id={item.id} name={item.name} iconUrl={item.iconUrl} builtin={item.builtin} size={large ? 44 : 28} />
    </Frame>
  )
}
