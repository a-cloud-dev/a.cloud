import type { ReactNode } from 'react'
import type { ComponentArtifactView, ComponentVersionView } from '@/types/api'
import { useT, type MessageKey } from '@/i18n'
import { Properties, Property, StatusChip, type ChipTone } from '@/ui/kit'
import { capabilityMessage, shortDigest, versionState, type VersionState } from './engine'

const STATES: Record<VersionState, { tone: ChipTone; label: MessageKey }> = {
  active: { tone: 'success', label: 'admin.engine.state.active' },
  installed: { tone: 'neutral', label: 'admin.engine.state.installed' },
  disabled: { tone: 'warning', label: 'admin.engine.state.disabled' },
  untrusted: { tone: 'error', label: 'admin.engine.state.untrusted' },
}

function Names({ names, empty }: { names: ReactNode[]; empty: string }) {
  if (names.length === 0) return <span className="text-muted-foreground">{empty}</span>
  return (
    <ul className="min-w-0 py-1">
      {names.map((name, index) => (
        <li key={index} className="break-all">
          {name}
        </li>
      ))}
    </ul>
  )
}

const code = (text: string) => <code className="font-mono text-xs">{text}</code>

export function VersionDetails({ version, active }: { version: ComponentVersionView; active: readonly ComponentArtifactView[] }) {
  const t = useT()
  const state = STATES[versionState(version, active)]
  const nothing = t('admin.engine.version.nothing')
  const imported = (required: boolean) => version.imports.filter((found) => found.required === required).map((found) => code(found.interface))
  const optional = imported(false)

  return (
    <article aria-label={`${version.name} ${version.version}`} className="min-w-0 border-t border-border pt-2">
      <h4 className="flex flex-wrap items-center gap-2 text-sm font-medium">
        {version.version}
        <StatusChip tone={state.tone} label={t(state.label)} />
        {version.source === null ? null : <span className="text-xs font-normal text-muted-foreground">{t('admin.engine.version.source', { name: version.source })}</span>}
      </h4>
      <Properties top>
        <Property label={t('admin.engine.version.digest')}>
          <code className="font-mono text-xs" title={version.digest}>
            {shortDigest(version.digest)}
          </code>
        </Property>
        <Property label={t('admin.engine.version.required')}>
          <Names names={imported(true)} empty={nothing} />
        </Property>
        {optional.length === 0 ? null : (
          <Property label={t('admin.engine.version.optional')}>
            <Names names={optional} empty={nothing} />
          </Property>
        )}
        <Property label={t('admin.engine.version.offers')}>
          <Names names={version.exports.map(code)} empty={nothing} />
        </Property>
        <Property label={t('admin.engine.version.asks')}>
          <Names
            names={version.requests.map((request) => (
              <>
                {t(capabilityMessage(request.capability), { resource: request.resource ?? '' })} {code(request.capability)}
              </>
            ))}
            empty={nothing}
          />
        </Property>
      </Properties>
    </article>
  )
}
