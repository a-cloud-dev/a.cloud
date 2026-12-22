import type { PluginSlotView, PluginSlotsResponse } from '@/types/api'
import { call } from '@/http/client'
import { withQuery } from '@/http/url'
import { Frame } from '@/ui/Box'
import { ZoneGate } from '@/ui/ZoneGate'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { SlotContent } from './SlotContent'

type Props = {
  target: string
  context?: Record<string, unknown>
}

export function PluginSlotHost({ target, context = {} }: Props) {
  const response = useAsyncResult<PluginSlotsResponse | null>(
    `slots:${target}`,
    () => call<PluginSlotsResponse>('get', withQuery('/plugins/slots', { target })),
    null,
    0,
  )
  const slots = response?.slots ?? []
  if (slots.length === 0) return null
  return (
    <div className="flex flex-col gap-3">
      {slots.map((slot) => (
        <SlotFrame key={`${slot.pluginId}:${slot.id}`} slot={slot} context={context} />
      ))}
    </div>
  )
}

export function SlotFrame({ slot, context = {} }: { slot: PluginSlotView; context?: Record<string, unknown> }) {
  return (
    <ZoneGate target={slot.pluginId} kind="plugin" title={slot.title} compact>
      <Frame tone="card" className="flex flex-col gap-2 p-3">
        <span className="text-xs font-semibold text-foreground">{slot.title}</span>
        <SlotContent slot={slot} context={context} />
      </Frame>
    </ZoneGate>
  )
}
