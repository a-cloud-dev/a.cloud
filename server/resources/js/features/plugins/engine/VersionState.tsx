import type { ComponentArtifactView, ComponentVersionView } from '@/types/api'
import { useT, type MessageKey } from '@/i18n'
import { StatusChip, type ChipTone } from '@/ui/kit'
import { versionState, type VersionState as State } from './engine'

const STATES: Record<State, { tone: ChipTone; label: MessageKey }> = {
  active: { tone: 'success', label: 'admin.engine.state.active' },
  installed: { tone: 'neutral', label: 'admin.engine.state.installed' },
  disabled: { tone: 'warning', label: 'admin.engine.state.disabled' },
  untrusted: { tone: 'error', label: 'admin.engine.state.untrusted' },
}

export function VersionState({ version, active }: { version: ComponentVersionView; active: readonly ComponentArtifactView[] }) {
  const t = useT()
  const state = STATES[versionState(version, active)]
  return (
    <span className="flex flex-wrap items-center gap-2 text-sm font-normal">
      {version.version}
      <StatusChip tone={state.tone} label={t(state.label)} />
      {version.source === null ? null : <span className="text-xs text-muted-foreground">{t('admin.engine.version.source', { name: version.source })}</span>}
    </span>
  )
}
