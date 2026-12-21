import { useState } from 'react'
import type { PluginCatalogItemView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { RowCheck } from '@/ui/RowCheck'

type Props = {
  name: string
  scopes: string[]
  granted: string[]
  onClose: () => void
  onConfirm: (scopes: string[]) => void
}

const scopeKeys = {
  'files:read': 'admin.store.permissions.filesRead',
  'files:write': 'admin.store.permissions.filesWrite',
  'projects:read': 'admin.store.permissions.projectsRead',
  'projects:write': 'admin.store.permissions.projectsWrite',
  'search:write': 'admin.store.permissions.searchWrite',
  'search:index': 'admin.store.permissions.searchIndex',
  'storage:collections': 'admin.store.permissions.collections',
  'webhooks:receive': 'admin.store.permissions.webhooks',
  'ai:tools': 'admin.store.permissions.aiTools',
} as const

export function scopeLabel(scope: string, t: ReturnType<typeof useT>) {
  const key = Object.entries(scopeKeys).find(([name]) => name === scope)?.[1]
  return key ? t(key) : scope
}

export function PluginPermissionsDialog({ name, scopes, granted, onClose, onConfirm }: Props) {
  const t = useT()
  const [changes, setChanges] = useState<Record<string, boolean>>({})
  const selected = scopes.filter((scope) => changes[scope] ?? granted.includes(scope))
  return (
    <Dialog
      open
      onOpenChange={(open) => { if (!open) onClose() }}
      title={t('admin.store.permissions.title')}
      description={t('admin.store.permissions.body', { name })}
      actions={
        <>
          <Button variant="outlined" onClick={onClose}>{t('admin.store.permissions.cancel')}</Button>
          <Button variant="filled" onClick={() => onConfirm(selected)}>{t('admin.store.permissions.confirm')}</Button>
        </>
      }
    >
      <p>{t('admin.store.permissions.restrictions')}</p>
      {scopes.length === 0 ? <p>{t('admin.store.permissions.none')}</p> : (
        <div className="flex flex-col gap-3">
          {scopes.map((scope) => (
            <label key={scope} className="flex items-center gap-2">
              <RowCheck
                checked={selected.includes(scope)}
                label={scope}
                onChange={(checked) => setChanges((current) => ({ ...current, [scope]: checked }))}
              />
              <span>{scopeLabel(scope, t)}</span>
            </label>
          ))}
        </div>
      )}
    </Dialog>
  )
}

export type PermissionReview = {
  name: string
  scopes: string[]
  granted: string[]
  file?: File
  item?: PluginCatalogItemView
}

export function PluginPermissionReview({ review, onClose, onUpload, onInstall }: {
  review: PermissionReview
  onClose: () => void
  onUpload: (file: File, scopes: string[]) => void
  onInstall: (item: PluginCatalogItemView, scopes: string[]) => void
}) {
  return (
    <PluginPermissionsDialog
      {...review}
      onClose={onClose}
      onConfirm={(scopes) => {
        onClose()
        if (review.file) onUpload(review.file, scopes)
        if (review.item) onInstall(review.item, scopes)
      }}
    />
  )
}
