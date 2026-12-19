import { useReducer, useRef, useState } from 'react'
import { router } from '@inertiajs/react'
import { ArrowLeftIcon, SaveIcon } from 'lucide-react'
import type { FileEntry, PluginActionResponse, PluginEditorPageView } from '@/types/api'
import { getBytes } from '@/http/bytes'
import { call } from '@/http/client'
import { urls, withQuery } from '@/http/url'
import { putBinary } from '@/http/xsrf'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { StatusChip } from '@/ui/kit'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { acceptsExport, runExport } from '@/ui/hooks/editorExport'
import { usePluginEditorBridge, type EditorExport } from '@/ui/hooks/usePluginEditorBridge'

type State = {
  revision: string
  dirty: boolean
  saving: boolean
  loaded: boolean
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
  const [pending, setPending] = useState<EditorExport | null>(null)
  const iframeRef = useRef<HTMLIFrameElement>(null)
  const [state, patch] = useReducer(merge, {
    revision: view.revision,
    dirty: false,
    saving: false,
    loaded: false,
  })

  const backHref = view.parentId ? urls.folder(view.parentId) : '/files'
  const assetSrc = `/plugin-assets/${encodeURIComponent(view.editor.pluginId)}/${encodeURIComponent(view.editor.pluginVersion)}/${view.editor.entry.replace(/^\/+/, '')}`

  const persist = (data: ArrayBuffer | string, contentType: string) => {
    if (!view.canEdit || state.saving) return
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
    onReady: () => {
      void getBytes(`/files/${view.file.id}/content`)
        .then((u8) => {
          const bytes = u8.slice().buffer
          const text = isTextMime(view.file.mime, view.file.name)
            ? new TextDecoder('utf-8').decode(u8)
            : undefined
          bridge.sendInit({
            exportFormat: view.editor.pluginId === 'tex' ? 'overleaf' : view.editor.pluginId === 'diagrams' ? 'png' : undefined,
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
      else notifyError(t('admin.store.editor.exportFailed'))
    },
    onDirty: (dirty) => patch({ dirty }),
    onSaveText: (text) => persist(text, view.file.mime || 'text/plain; charset=utf-8'),
    onSaveBytes: (bytes) => persist(bytes, view.file.mime || 'application/octet-stream'),
    onRpc: (action, payload) =>
      call<PluginActionResponse>('post', `/plugins/${encodeURIComponent(view.editor.pluginId)}/action`, {
        action,
        payload,
      }),
    onToast: (message) => notify(message),
    onNavigate: (href) => router.visit(href),
  })

  return (
    <div data-full-page-editor="" className="flex h-full min-h-0 flex-col bg-background">
      <header className="flex h-12 shrink-0 items-center justify-between gap-2 border-b border-border px-2 sm:px-4">
        <div className="flex min-w-0 items-center gap-2">
          <Button variant="text" compact icon={ArrowLeftIcon} href={backHref}>
            {t('admin.store.editor.back')}
          </Button>
          {view.editor.iconUrl ? (
            <img src={view.editor.iconUrl} alt="" width={20} height={20} className="size-5 shrink-0 object-contain" />
          ) : null}
          <span className="truncate text-sm font-medium text-foreground">{view.file.name}</span>
          <span className="hidden shrink-0 text-xs text-muted-foreground sm:inline">{view.editor.title}</span>
        </div>

        <div className="flex shrink-0 items-center gap-2">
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
                {t('admin.store.editor.save')}
              </Button>
            </>
          ) : (
            <StatusChip tone="neutral" label={t('admin.store.editor.readOnly')} />
          )}
        </div>
      </header>

      {pending && (
        <ConfirmDialog
          title={t(pending.type === 'acloud:overleaf' ? 'admin.store.editor.texTitle' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfTitle' : 'admin.store.editor.pngTitle')}
          description={t(pending.type === 'acloud:overleaf' ? 'admin.store.editor.texBody' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfBody' : 'admin.store.editor.pngBody')}
          confirmLabel={t(pending.type === 'acloud:overleaf' ? 'admin.store.editor.texSubmit' : pending.type === 'acloud:export-pdf' ? 'admin.store.editor.pdfSubmit' : 'admin.store.editor.pngSubmit')}
          cancelLabel={t('office.common.cancel')}
          danger={false}
          onCancel={() => setPending(null)}
          onConfirm={() => {
            runExport(pending, view.file.name)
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
