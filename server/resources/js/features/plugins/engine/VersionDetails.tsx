import type { ReactNode } from 'react'
import type { ComponentArtifactView, ComponentVersionView } from '@/types/api'
import { useT } from '@/i18n'
import { Properties, Property } from '@/ui/kit'
import { capabilityMessage, shortDigest } from './engine'
import { VersionState } from './VersionState'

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
  const nothing = t('admin.engine.version.nothing')
  const imported = (required: boolean) => version.imports.filter((found) => found.required === required).map((found) => code(found.interface))
  const optional = imported(false)

  return (
    <article aria-label={`${version.name} ${version.version}`} className="min-w-0 border-t border-border pt-2">
      <h4>
        <VersionState version={version} active={active} />
      </h4>
      <Properties top>
        <Property label={t('admin.engine.version.digest')}>
          <code className="font-mono text-xs" title={version.digest}>
            {shortDigest(version.digest)}
          </code>
        </Property>
        {version.authorKey === null ? null : (
          <Property label={t('admin.engine.version.author')}>
            <code className="font-mono text-xs break-all">{version.authorKey}</code>
          </Property>
        )}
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
