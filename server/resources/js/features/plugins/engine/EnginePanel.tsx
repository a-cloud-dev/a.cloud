import { useReducer } from 'react'
import type { ComponentEngineView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { managedSentence } from '@/features/store/light'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Disclosure } from '@/ui/Disclosure'
import type { Pending } from './confirm'
import type { Cutover } from './CutoverChoice'
import { groupPlugins, initialSelection, type Failure, type Selection } from './engine'
import { EngineAccess } from './EngineAccess'
import { EngineHistory } from './EngineHistory'
import { EnginePlugins } from './EnginePlugins'
import { EngineReview } from './EngineReview'
import { EngineSources, SourceKeys } from './EngineSources'
import { EngineStatus, EngineTrouble } from './EngineStatus'
import { EngineVersions } from './EngineVersions'
import { useEngineActions } from './useEngineActions'

const FAILURES = { conflict: 'admin.engine.error.conflict', refused: 'admin.engine.error.refused', other: 'admin.engine.error.unsaved', managed: 'admin.engine.error.unsaved' } as const

function FailureNotice({ failure, onDismiss }: { failure: Failure; onDismiss: () => void }) {
  const t = useT()
  const format = useFormat()
  return (
    <Callout tone="danger" title={t(FAILURES[failure.kind])}>
      {failure.kind === 'managed' ? <p>{managedSentence(t, format, failure.errors)}</p> : null}
      {failure.kind === 'managed' || failure.reason === null ? null : (
        <Disclosure title={t('admin.engine.details')}>
          <p className="break-words font-mono text-xs">{failure.reason}</p>
        </Disclosure>
      )}
      <Button variant="outlined" compact onClick={onDismiss}>
        {t('admin.engine.error.dismiss')}
      </Button>
    </Callout>
  )
}

type Choices = { selection: Selection; cutover: Cutover; pending: Pending | null }

const merge = (choices: Choices, patch: Partial<Choices>): Choices => ({ ...choices, ...patch })

const startingFrom = (engine: ComponentEngineView): Choices => ({ selection: initialSelection(engine), cutover: 'drain', pending: null })

export function EnginePanel({ engine }: { engine: ComponentEngineView }) {
  const t = useT()
  const actions = useEngineActions()
  const [{ selection, cutover, pending }, patch] = useReducer(merge, engine, startingFrom)
  const ask = (next: Pending) => patch({ pending: next })
  const setCutover = (next: Cutover) => patch({ cutover: next })
  const plugins = groupPlugins(engine.versions)
  const names = new Map(plugins.map((plugin) => [plugin.id, plugin.name]))
  const active = engine.runtime?.active?.order ?? []

  const confirm = () => {
    pending?.run()
    patch({ pending: null })
  }

  return (
    <div data-testid="engine-panel" className="flex min-w-0 flex-col gap-4">
      {actions.failure === null ? null : <FailureNotice failure={actions.failure} onDismiss={actions.dismiss} />}
      <EngineTrouble runtime={engine.runtime} />
      <EngineSources sources={engine.sources} actions={actions} ask={ask} />
      <EnginePlugins plugins={plugins} active={active} actions={actions} ask={ask} />
      <EngineAccess engine={engine} names={names} actions={actions} ask={ask} />
      <Disclosure title={t('admin.engine.details')}>
        <div className="flex min-w-0 flex-col gap-4">
          <EngineStatus runtime={engine.runtime} />
          <SourceKeys sources={engine.sources} />
          <EngineHistory engine={engine} names={names} cutover={cutover} onCutover={setCutover} actions={actions} ask={ask} />
          <EngineVersions plugins={plugins} active={active} selection={selection} onSelect={(next) => patch({ selection: next })} />
        </div>
      </Disclosure>
      {engine.review === null ? null : (
        <EngineReview engine={engine} review={engine.review} names={names} selection={selection} cutover={cutover} onCutover={setCutover} actions={actions} ask={ask} />
      )}
      {pending === null ? null : (
        <ConfirmDialog
          title={pending.title}
          description={pending.description}
          confirmLabel={pending.confirmLabel}
          onConfirm={confirm}
          onCancel={() => patch({ pending: null })}
        />
      )}
    </div>
  )
}
