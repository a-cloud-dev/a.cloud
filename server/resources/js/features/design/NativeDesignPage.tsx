import { lazy, Suspense, useReducer, useRef, useState, type KeyboardEvent } from 'react'
import { router } from '@inertiajs/react'
import { ArrowDownToLineIcon, ArrowLeftIcon, RefreshCwIcon, SaveIcon, UsersIcon } from 'lucide-react'
import { canAuthorDesignTextAndFrames } from '@/apps/designEngine'
import { PluginLogo } from '@/apps/icons'
import { getBytes } from '@/http/bytes'
import { urls, withQuery } from '@/http/url'
import { putBinary } from '@/http/xsrf'
import { useT } from '@/i18n'
import type { FileEntry, PluginEditorPageView } from '@/types/api'
import { PageTitle } from '@/ui/AppHeader'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { StatusChip } from '@/ui/kit'
import { acceptsExport, runExport } from '@/ui/hooks/editorExport'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { isTypingTarget } from '@/ui/hooks/useHotkeys'
import { useDirtyDocumentWarning } from '@/ui/hooks/useDirtyDocumentWarning'
import { useEditorResource } from '@/ui/hooks/useEditorResource'
import { DesignLinks } from '@/features/plugins/light'
import { BarEnd, TopBar } from '@/features/shell/light'
import { designCopyName, DESIGN_MIME, startDesignEngine, type DesignEngine } from './engineClient'
import type { DesignAction, DesignRender, DesignSnapshot } from './model'
import { NativeDesignEditor } from './NativeDesignEditor'

const ShareDialog = lazy(() => import('@/features/share/ShareDialog'))

type ReadyEngine = {
  engine: DesignEngine
  snapshot: DesignSnapshot
  render: DesignRender
  dispose: () => void
}

type ReadyState = {
  snapshot: DesignSnapshot
  render: DesignRender
  selection: string | null
  saving: boolean
  busy: boolean
  dirty: boolean
  leave: boolean
  share: boolean
  copied: boolean
}

function merge(state: ReadyState, changes: Partial<ReadyState>): ReadyState {
  return { ...state, ...changes }
}

async function start(view: PluginEditorPageView, signal: AbortSignal): Promise<ReadyEngine> {
  const engine = startDesignEngine(view.editor.pluginVersion)
  const dispose = () => engine.dispose()
  signal.addEventListener('abort', dispose, { once: true })
  try {
    const bytes = await getBytes(`/files/${view.file.id}/content`, signal)
    const snapshot = await engine.open(view.file.name, bytes)
    const render = await engine.render()
    return { engine, snapshot, render, dispose }
  } catch (error) {
    engine.dispose()
    throw error
  } finally {
    signal.removeEventListener('abort', dispose)
  }
}

function ReadyWorkspace({ view, resource }: { view: PluginEditorPageView; resource: ReadyEngine }) {
  const t = useT()
  const { file } = view
  const importing = view.editor.id === 'figma-import'
  const canEdit = importing || view.canEdit
  const back = view.parentId ? urls.folder(view.parentId) : '/files'
  const revision = useRef(view.revision)
  const execution = useRef(false)
  const [state, patch] = useReducer(merge, {
    snapshot: resource.snapshot, render: resource.render, selection: null, saving: false, busy: false,
    dirty: false, leave: false, share: false, copied: false,
  })
  useDirtyDocumentWarning(state.dirty)

  const run = async (action: DesignAction) => {
    if (execution.current || (!canEdit && action.op !== 'page.select')) return
    execution.current = true
    patch({ busy: true })
    try {
      const snapshot = await resource.engine.run(action)
      patch(action.op === 'page.select' ? { snapshot, selection: null } : { snapshot, dirty: true, copied: false })
      patch({ render: await resource.engine.render() })
      return snapshot
    } catch (reason) {
      notifyError(reason instanceof Error ? reason.message : t('admin.store.editor.saveFailed'))
    } finally {
      execution.current = false
      patch({ busy: false })
    }
  }

  const save = async () => {
    if (!canEdit || execution.current) return
    execution.current = true
    patch({ saving: true })
    try {
      const bytes = await resource.engine.save()
      if (importing) {
        const name = designCopyName(file.name)
        const request = { type: 'acloud:design-download' as const, name, bytes }
        if (!acceptsExport('design', request)) throw new Error(t('admin.store.editor.exportFailed'))
        runExport(request, name)
        patch({ dirty: false, copied: true })
      } else {
        const url = withQuery(`/files/${file.id}/plugin-bytes`, { revision: revision.current })
        const saved = await putBinary<FileEntry>(url, bytes, DESIGN_MIME)
        revision.current = saved.etag
        patch({ dirty: false })
        notify(t('admin.store.editor.saved'))
      }
    } catch {
      notifyError(t('admin.store.editor.saveFailed'))
    } finally {
      execution.current = false
      patch({ saving: false })
    }
  }

  const saveShortcut = (event: KeyboardEvent) => {
    if (event.defaultPrevented || !canEdit || isTypingTarget(event.target) || event.altKey || !(event.metaKey || event.ctrlKey) || event.key.toLowerCase() !== 's') return
    if (event.target instanceof HTMLElement && event.target.closest('[role="dialog"]')) return
    event.preventDefault()
    if (!event.repeat && !state.saving && !state.busy && (importing || state.dirty)) void save()
  }

  return (
    <div className="flex h-dvh min-h-0 min-w-0 flex-col overflow-hidden bg-background" data-design-native="" onKeyDown={saveShortcut}>
      <TopBar busy={state.saving}>
        <div className="flex min-w-0 flex-1 items-center gap-2">
          <Button compact variant="text" icon={ArrowLeftIcon} onClick={() => state.dirty ? patch({ leave: true }) : router.visit(back)}>
            <span className="sr-only sm:not-sr-only">{t('admin.store.editor.back')}</span>
          </Button>
          <PluginLogo id="design" name={view.editor.title} iconUrl={view.editor.iconUrl} size={24} />
          <div className="min-w-0" title={file.name}>
            <PageTitle size="base" className="truncate text-sm">{file.name}</PageTitle>
          </div>
          <div className="hidden shrink-0 xl:block">
            <StatusChip tone={state.dirty ? 'warning' : 'neutral'} label={t(state.dirty ? 'admin.store.editor.unsaved' : importing ? state.copied ? 'admin.store.editor.designLocalCopy' : 'admin.store.editor.figmaImport' : canEdit ? 'admin.store.editor.saved' : 'admin.store.editor.readOnly')} />
          </div>
        </div>
        <BarEnd>
          {!importing ? (
            <div className="flex items-center gap-1">
              <DesignLinks file={file} dirty={state.dirty} />
              {file.canShare ? (
                <Button compact variant="tonal" icon={UsersIcon} onClick={() => patch({ share: true })}>
                  <span className="sr-only sm:not-sr-only">{t('files.action.share')}</span>
                </Button>
              ) : null}
            </div>
          ) : null}
          {canEdit ? (
            <Button compact variant="filled" icon={importing ? ArrowDownToLineIcon : SaveIcon} aria-keyshortcuts="Control+S Meta+S" disabled={state.saving || state.busy || (!importing && !state.dirty)} onClick={() => void save()}>
              <span className="sr-only sm:not-sr-only">{t(importing ? 'admin.store.editor.figmaCopy' : 'admin.store.editor.save')}</span>
            </Button>
          ) : null}
        </BarEnd>
      </TopBar>
      {state.snapshot.issues.length ? (
        <Callout tone="warning" title={t('design.importWarnings')}>{state.snapshot.issues.slice(0, 5).join(' · ')}</Callout>
      ) : null}
      <main id="main" className="flex min-h-0 min-w-0 flex-1">
        <NativeDesignEditor snapshot={state.snapshot} render={state.render} readOnly={!canEdit} authoring={canAuthorDesignTextAndFrames(view.editor)} busy={state.busy || state.saving} selectedId={state.selection} onSelect={(selection) => patch({ selection })} run={run} />
      </main>
      {state.share ? <Suspense fallback={null}><ShareDialog entry={file} onClose={() => patch({ share: false })} /></Suspense> : null}
      {state.leave ? (
        <ConfirmDialog title={t('admin.store.editor.designLeaveTitle')} description={t('admin.store.editor.designLeaveBody')} confirmLabel={t('admin.store.editor.designLeaveSubmit')} cancelLabel={t('office.common.cancel')} onConfirm={() => router.visit(back)} onCancel={() => patch({ leave: false })} />
      ) : null}
    </div>
  )
}

export default function NativeDesignPage({ view }: { view: PluginEditorPageView }) {
  const t = useT()
  const [attempt, setAttempt] = useState(0)
  const resource = useEditorResource(`${view.file.id}:${view.editor.pluginVersion}:${attempt}`, (signal) => start(view, signal))
  if (resource.kind === 'ready') return <ReadyWorkspace view={view} resource={resource.value} />
  return (
    <main id="main" className="grid min-h-dvh place-items-center bg-background p-4">
      <Callout tone={resource.kind === 'failed' ? 'warning' : 'info'} title={t(resource.kind === 'failed' ? 'admin.store.editor.loadFailed' : 'design.loading')}>
        {resource.kind === 'failed' ? <Button compact variant="outlined" icon={RefreshCwIcon} onClick={() => setAttempt((next) => next + 1)}>{t('design.retry')}</Button> : null}
      </Callout>
    </main>
  )
}
