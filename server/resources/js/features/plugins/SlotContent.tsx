import type { PluginSlotView } from '@/types/api'
import { useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { DeclarativeSlot } from './renderers/DeclarativeSlot'
import { SandboxedCanvas } from './renderers/SandboxedCanvas'

type Props = {
  slot: Pick<PluginSlotView, 'pluginId' | 'pluginVersion' | 'mode' | 'entry' | 'title'>
  context: Record<string, unknown>
  canvasClass?: string
}

export function SlotContent({ slot, context, canvasClass }: Props) {
  const t = useT()
  if (slot.mode === 'unsupported') return <Callout>{t('shell.plugins.unsupported')}</Callout>
  if (slot.mode === 'canvas') {
    return <SandboxedCanvas pluginId={slot.pluginId} pluginVersion={slot.pluginVersion} entry={slot.entry} title={slot.title} heightClass={canvasClass} />
  }
  return <DeclarativeSlot pluginId={slot.pluginId} entry={slot.entry} context={context} />
}
