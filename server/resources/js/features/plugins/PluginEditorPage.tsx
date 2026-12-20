import { lazy, Suspense, useReducer, useRef, useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import { ArrowLeftIcon, SaveIcon, UsersIcon } from 'lucide-react'
import type {
  FileEntry,
  PluginActionResponse,
  PluginEditorPageView,
  TexCollaborator,
  TexProjectView,
} from '@/types/api'
import { getBytes } from '@/http/bytes'
import { call } from '@/http/client'
import { urls, withQuery } from '@/http/url'
import { putBinary } from '@/http/xsrf'
import { useT } from '@/i18n'
import { Avatar } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { acceptsExport, runExport } from '@/ui/hooks/editorExport'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { usePluginEditorBridge, type EditorExport } from '@/ui/hooks/usePluginEditorBridge'
import { StatusChip } from '@/ui/kit'
import { useDirtyDocumentWarning } from '@/ui/hooks/useDirtyDocumentWarning'
import { DesignLinks } from './DesignLinks'
import { projectAction, projectPayload } from './texProject'

const ShareDialog = lazy(() => import('@/features/share/ShareDialog'))

type State = {
  dirty: boolean
  saving: boolean
  loaded: boolean
  shareOpen: boolean
  leaveOpen: boolean
  designCopyOnly: boolean
  collaborators: TexCollaborator[]
  projectName: string
  projectEntry: FileEntry | null
}

function merge(state: State, patch: Partial<State>): State {
  return { ...state, ...patch }
}

function isTextMime(mime: string, name: string): boolean {
  if (mime.startsWith('text/') || mime === 'application/json' || mime === 'application/xml') return true
  return /\.(md|markdown|txt|json|yaml|yml|toml|csv|svg|xml|html|css|js|ts)$/i.test(name)
}

export function PluginEditorPage({ view }: { view: PluginEditorPageView }) {
  const t = useT()
  const { props } = usePage()
  const aiEnabled = props.aiEnabled === true
  const currentUser = props.me ? { id: props.me.id, name: props.me.displayName } : undefined

  const [pending, setPending] = useState<EditorExport | null>(null)
  const project = useRef<TexProjectView | null>(null)
  const iframeRef = useRef<HTMLIFrameElement>(null)
  const revision = useRef(view.revision)
  const saving = useRef(false)
  const [state, patch] = useReducer(merge, {
    dirty: false,
    saving: false,
    loaded: false,
    shareOpen: false,
    leaveOpen: false,
    designCopyOnly: false,
    collaborators: [],
    projectName: '',
    projectEntry: null,
  })

  const isDesign = view.editor.pluginId === 'design'
  const isFigmaImport = isDesign && view.editor.id === 'figma-import'
  useDirtyDocumentWarning(isDesign && state.dirty)

  const { shareOpen, collaborators, projectName } = state
  const shareTarget = state.projectEntry ?? view.file
  const backHref = view.parentId ? urls.folder(view.parentId) : '/files'
  const assetSrc = `/plugin-assets/${encodeURIComponent(view.editor.pluginId)}/${encodeURIComponent(view.editor.pluginVersion)}/${view.editor.entry.replace(/^\/+/, '')}`

  const persist = (data: ArrayBuffer | string, contentType: string, requestId?: string) => {
    const wrongDesignFormat = isDesign && (!(data instanceof ArrayBuffer) || !view.file.name.toLowerCase().endsWith('.figcraft') || !requestId)
    if (!view.canEdit || saving.current || project.current || state.designCopyOnly || wrongDesignFormat) {
      if (requestId) bridge.notifySaveFailed(requestId)
      return
    }
    saving.current = true
    patch({ saving: true })
    const url = withQuery(`/files/${view.file.id}/plugin-bytes`, { revision: revision.current })
    void putBinary<FileEntry>(url, data, contentType)
      .then((updated) => {
        revision.current = updated.etag
        patch(requestId ? { saving: false } : { saving: false, dirty: false })
        bridge.notifySaved(updated.etag, requestId)
        notify(t('admin.store.editor.saved'))
      })
      .catch(() => {
        patch({ saving: false })
        bridge.notifySaveFailed(requestId)
        notifyError(t('admin.store.editor.saveFailed'))
      })
      .finally(() => { saving.current = false })
  }

  const bridge = usePluginEditorBridge(iframeRef, {
    onReady: () => {
      const tex = view.editor.pluginId === 'tex'
      void (tex ? call<TexProjectView>('get', `/files/${view.file.id}/tex-project`) : Promise.resolve(null))
        .then(async (result) => {
          const workspace = result && projectPayload(result, view.file.id)
          project.current = workspace ? result : null
          patch({ projectName: workspace?.name ?? '', projectEntry: result?.projectEntry ?? null })
          const active = result?.files.find((file) => file.id === view.file.id)
          const u8 = workspace && active ? new TextEncoder().encode(active.text) : await getBytes(`/files/${view.file.id}/content`)
          const bytes = u8.slice().buffer
          const text = isTextMime(view.file.mime, view.file.name)
            ? new TextDecoder('utf-8').decode(u8)
            : undefined
          bridge.sendInit({
            project: workspace ?? undefined,
            exportFormat: view.editor.pluginId === 'tex' ? 'overleaf' : view.editor.pluginId === 'diagrams' ? 'png' : undefined,
            aiEnabled,
            serverTex: view.serverTex,
            currentUser,
            name: view.file.name,
            mime: view.file.mime,
            canEdit: view.canEdit,
            bytes,
            text,
          })
          patch({ loaded: true })
        })
        .catch(() => {
          notifyError(t('admin.store.editor.loadFailed'))
        })
    },
    onExport: (request) => {
      if (acceptsExport(view.editor.pluginId, request)) setPending((current) => current ?? request)
      else {
        if (request.type === 'acloud:design-download' && request.requestId) bridge.notifyDesignDownload(request.requestId, false)
        notifyError(t('admin.store.editor.exportFailed'))
      }
    },
    onDirty: (dirty) => patch({ dirty }),
    onSaveText: (text) => persist(text, view.file.mime || 'text/plain; charset=utf-8'),
    onSaveBytes: (bytes, requestId) => persist(bytes, view.file.mime || 'application/octet-stream', requestId),
    onRpc: (action, payload) => {
      if (view.editor.pluginId === 'tex' && action.startsWith('tex:')) {
        return projectAction(
          {
            project: project.current,
            fileId: view.file.id,
            fileName: view.file.name,
            aiEnabled,
            onCollaborators: (people) => patch({ collaborators: people }),
          },
          action,
          payload,
        )
      }
      return call<PluginActionResponse>('post', `/plugins/${encodeURIComponent(view.editor.pluginId)}/action`, {
        action,
        payload,
      })
    },
    onToast: (message) => notify(message),
    onNavigate: (href) => router.visit(href),
  })

  const others = collaborators.filter((person) => person.userId !== currentUser?.id)

  return (
    <div data-full-page-editor="" className="flex h-full min-h-0 flex-col bg-background">
      <header className="flex h-12 shrink-0 items-center justify-between gap-2 border-b border-border px-2 sm:px-4">
        <div className="flex min-w-0 items-center gap-2">
          <Button variant="text" compact icon={ArrowLeftIcon} {...(isDesign && state.dirty ? { onClick: () => patch({ leaveOpen: true }) } : { href: backHref })}>
            <span className="sr-only sm:not-sr-only">{t('admin.store.editor.back')}</span>
          </Button>
          <span className="truncate text-sm font-medium text-foreground">{projectName || view.file.name}</span>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {others.length > 0 ? (
            <div className="hidden items-center -space-x-1.5 pr-1 sm:flex" aria-label={t('nav.shared.short')}>
              {others.slice(0, 4).map((person) => (
                <span
                  key={person.userId}
                  title={`${person.displayName} · ${person.activePath}:${person.line}`}
                  className="inline-flex rounded-full ring-2 ring-background"
                >
                  <Avatar name={person.displayName} label={person.displayName} size={28} />
                </span>
              ))}
            </div>
          ) : null}
          {isDesign && !isFigmaImport ? <DesignLinks file={view.file} dirty={state.dirty} /> : null}
          {shareTarget.canShare ? (
            <Button variant="tonal" compact icon={UsersIcon} onClick={() => patch({ shareOpen: true })}>
              <span className="sr-only sm:not-sr-only">{t('files.action.share')}</span>
            </Button>
          ) : null}
          {isFigmaImport ? (
            <>
              <StatusChip tone="neutral" label={t('admin.store.editor.figmaImport')} />
              <Button variant="filled" compact icon={SaveIcon} disabled={!state.loaded} onClick={() => bridge.requestSave()}>
                <span className="sr-only sm:not-sr-only">{t('admin.store.editor.figmaCopy')}</span>
              </Button>
            </>
          ) : view.canEdit ? (
            <>
              <StatusChip
                tone={state.dirty ? 'warning' : 'success'}
                label={state.dirty ? t('admin.store.editor.unsaved') : state.designCopyOnly ? t('admin.store.editor.designLocalCopy') : t('admin.store.editor.saved')}
              />
              <Button
                variant="filled"
                compact
                icon={SaveIcon}
                disabled={!state.loaded || state.saving || !state.dirty}
                onClick={() => bridge.requestSave()}
              >
                <span className="sr-only sm:not-sr-only">{t('admin.store.editor.save')}</span>
              </Button>
            </>
          ) : (
            <StatusChip tone="neutral" label={t('admin.store.editor.readOnly')} />
          )}
        </div>
      </header>

      {state.leaveOpen ? (
        <ConfirmDialog
          title={t('admin.store.editor.designLeaveTitle')}
          description={t('admin.store.editor.designLeaveBody')}
          confirmLabel={t('admin.store.editor.designLeaveSubmit')}
          cancelLabel={t('office.common.cancel')}
          onCancel={() => patch({ leaveOpen: false })}
          onConfirm={() => {
            patch({ leaveOpen: false })
            router.visit(backHref)
          }}
        />
      ) : null}

      {shareOpen ? (
        <Suspense fallback={null}>
          <ShareDialog entry={shareTarget} onClose={() => patch({ shareOpen: false })} />
        </Suspense>
      ) : null}

      {pending && (
        <ConfirmDialog
          title={t(pending.type === 'acloud:design-download' ? 'admin.store.editor.designDownloadTitle' : pending.type === 'acloud:overleaf' ? 'admin.store.editor.texTitle' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfTitle' : 'admin.store.editor.pngTitle')}
          description={pending.type === 'acloud:design-download' ? t('admin.store.editor.designDownloadBody', { name: pending.name }) : t(pending.type === 'acloud:overleaf' ? 'admin.store.editor.texBody' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfBody' : 'admin.store.editor.pngBody')}
          confirmLabel={t(pending.type === 'acloud:design-download' ? 'admin.store.editor.designDownloadSubmit' : pending.type === 'acloud:overleaf' ? 'admin.store.editor.texSubmit' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfSubmit' : 'admin.store.editor.pngSubmit')}
          cancelLabel={t('office.common.cancel')}
          danger={false}
          onCancel={() => {
            if (pending.type === 'acloud:design-download' && pending.requestId) bridge.notifyDesignDownload(pending.requestId, false)
            setPending(null)
          }}
          onConfirm={() => {
            runExport(pending, projectName ? `${projectName}.tex` : view.file.name)
            if (pending.type === 'acloud:design-download' && pending.requestId) {
              patch({ designCopyOnly: true })
              bridge.notifyDesignDownload(pending.requestId, true)
            }
            setPending(null)
          }}
        />
      )}
      <iframe
        ref={iframeRef}
        src={assetSrc}
        title={`${view.file.name} — ${view.editor.title}`}
        sandbox="allow-scripts"
        onLoad={() => bridge.pushTheme()}
        className="min-h-0 w-full flex-1 border-0 bg-background"
      />
    </div>
  )
}
