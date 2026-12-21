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
import { acceptsExport, exportFormat, runExport } from '@/ui/hooks/editorExport'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { usePluginEditorBridge, type EditorExport } from '@/ui/hooks/usePluginEditorBridge'
import { StatusChip } from '@/ui/kit'
import { projectAction, projectPayload } from './texProject'

const ShareDialog = lazy(() => import('@/features/share/ShareDialog'))

type State = {
  revision: string
  dirty: boolean
  saving: boolean
  loaded: boolean
  shareOpen: boolean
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
  const [state, patch] = useReducer(merge, {
    revision: view.revision,
    dirty: false,
    saving: false,
    loaded: false,
    shareOpen: false,
    collaborators: [],
    projectName: '',
    projectEntry: null,
  })

  const { shareOpen, collaborators, projectName } = state
  const shareTarget = state.projectEntry ?? view.file
  const backHref = view.parentId ? urls.folder(view.parentId) : '/files'
  const assetSrc = `/plugin-assets/${encodeURIComponent(view.editor.pluginId)}/${encodeURIComponent(view.editor.pluginVersion)}/${view.editor.entry.replace(/^\/+/, '')}`

  const persist = (data: ArrayBuffer | string, contentType: string) => {
    if (!view.canEdit || state.saving || project.current) return
    patch({ saving: true })
    const url = withQuery(`/files/${view.file.id}/plugin-bytes`, { revision: state.revision })
    void putBinary<FileEntry>(url, data, contentType)
      .then((updated) => {
        patch({ saving: false, dirty: false, revision: updated.etag })
        bridge.notifySaved(updated.etag)
        notify(t('admin.store.editor.saved'))
      })
      .catch(() => {
        patch({ saving: false })
        bridge.notifySaveFailed()
        notifyError(t('admin.store.editor.saveFailed'))
      })
  }

  const bridge = usePluginEditorBridge(iframeRef, {
    onProtocolError: () => notifyError(t('admin.store.editor.incompatible')),
    onReady: () => {
      const tex = view.editor.pluginId === 'tex'
      void (tex ? call<TexProjectView>('get', `/files/${view.file.id}/tex-project`) : Promise.resolve(null))
        .then(async (result) => {
          if (result && !view.canEdit) {
            for (const file of result.files) file.canEdit = false
          }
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
            exportFormat: exportFormat(view.editor),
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
      if (acceptsExport(view.editor.pluginId, request, view.editor.capabilities)) setPending((current) => current ?? request)
      else notifyError(t('admin.store.editor.exportFailed'))
    },
    onDirty: (dirty) => patch({ dirty }),
    onSaveText: (text) => persist(text, view.file.mime || 'text/plain; charset=utf-8'),
    onSaveBytes: (bytes) => persist(bytes, view.file.mime || 'application/octet-stream'),
    onRpc: async (action, payload) => {
      if (view.editor.pluginId === 'tex' && action.startsWith('tex:')) {
        if (!view.canEdit && !['tex:presence', 'tex:compile', 'tex:comments.list', 'tex:versions.list', 'tex:versions.content'].includes(action)) {
          throw new Error(t('admin.store.editor.readOnly'))
        }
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
          <Button variant="text" compact icon={ArrowLeftIcon} href={backHref}>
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
          {shareTarget.canShare ? (
            <Button variant="tonal" compact icon={UsersIcon} onClick={() => patch({ shareOpen: true })}>
              <span className="sr-only sm:not-sr-only">{t('files.action.share')}</span>
            </Button>
          ) : null}
          {view.canEdit ? (
            <>
              <StatusChip
                tone={state.dirty ? 'warning' : 'success'}
                label={state.dirty ? t('admin.store.editor.unsaved') : t('admin.store.editor.saved')}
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

      {shareOpen ? (
        <Suspense fallback={null}>
          <ShareDialog entry={shareTarget} onClose={() => patch({ shareOpen: false })} />
        </Suspense>
      ) : null}

      {pending && (
        <ConfirmDialog
          title={t(pending.type === 'acloud:overleaf' ? 'admin.store.editor.texTitle' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfTitle' : 'admin.store.editor.pngTitle')}
          description={t(pending.type === 'acloud:overleaf' ? 'admin.store.editor.texBody' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfBody' : 'admin.store.editor.pngBody')}
          confirmLabel={t(pending.type === 'acloud:overleaf' ? 'admin.store.editor.texSubmit' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfSubmit' : 'admin.store.editor.pngSubmit')}
          cancelLabel={t('office.common.cancel')}
          danger={false}
          onCancel={() => setPending(null)}
          onConfirm={() => {
            runExport(pending, projectName ? `${projectName}.tex` : view.file.name)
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
