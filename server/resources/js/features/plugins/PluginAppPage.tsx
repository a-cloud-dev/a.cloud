import type { PluginCatalogItemView } from '@/types/api'
import { Card } from '@/ui/Card'
import { Page } from '@/ui/Page'
import { StatusChip } from '@/ui/kit'
import { ZoneGate } from '@/ui/ZoneGate'
import { SlotFrame } from './PluginSlotHost'
import { SandboxedCanvas } from './renderers/SandboxedCanvas'

export function PluginAppPage({ plugin, path }: { plugin: PluginCatalogItemView; path: string }) {
  const appSlots = plugin.slots.filter((slot) => slot.target === 'app' || slot.target === 'app.main')
  const singleCanvas = appSlots.length === 1 && appSlots[0].mode === 'canvas' ? appSlots[0] : null

  if (singleCanvas) {
    return (
      <div data-full-page-editor="" className="flex h-full min-h-0 flex-1 flex-col bg-background">
        <ZoneGate target={plugin.id} kind="plugin" title={plugin.name}>
          <SandboxedCanvas
            pluginId={singleCanvas.pluginId}
            pluginVersion={singleCanvas.pluginVersion}
            entry={singleCanvas.entry}
            title={singleCanvas.title}
            fullBleed
          />
        </ZoneGate>
      </div>
    )
  }

  return (
    <Page title={plugin.name} lead={plugin.description || undefined}>
      <ZoneGate target={plugin.id} kind="plugin" title={plugin.name}>
        <div className="flex flex-col gap-4">
          {appSlots.length > 0 ? (
            appSlots.map((slot) => <SlotFrame key={slot.id} slot={slot} context={{ path }} />)
          ) : (
            <Card title={plugin.name} description={path || undefined}>
              <div className="flex flex-wrap gap-2">
                <StatusChip tone="success" label={`v${plugin.version}`} />
                <StatusChip tone="neutral" label={plugin.runtime} />
              </div>
            </Card>
          )}
        </div>
      </ZoneGate>
    </Page>
  )
}

export function PluginPublicPage({ plugin, path, data }: { plugin: PluginCatalogItemView; path: string; data: unknown }) {
  const publicSlots = plugin.slots.filter((slot) => slot.target === 'public' || slot.target === 'public.main')
  return (
    <Page title={plugin.name} lead={plugin.description || undefined}>
      <ZoneGate target={plugin.id} kind="plugin" title={plugin.name}>
        <div className="flex flex-col gap-4">
          {publicSlots.length > 0 ? (
            publicSlots.map((slot) => <SlotFrame key={slot.id} slot={slot} context={{ path, data }} />)
          ) : (
            <Card title={plugin.name} description={path || undefined}>
              <StatusChip tone="success" label={`v${plugin.version}`} />
            </Card>
          )}
        </div>
      </ZoneGate>
    </Page>
  )
}
