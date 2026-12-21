import { useReducer } from 'react'
import type { PluginCatalogItemView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Dialog } from '@/ui/Dialog'
import { ExtensionMark } from './ExtensionMark'
import { scopeLabel } from './PluginPermissionsDialog'
import { bundleApps, bundles } from './bundleDefinitions'
import { storeApi } from './storeApi'

type Result = { id: string; ok: boolean }

export function PluginBundles({ catalog, onChanged }: { catalog: PluginCatalogItemView[]; onChanged: () => void }) {
  const t = useT()
  const [state, patch] = useReducer(
    (current: { review: string | null; busy: boolean; results: Result[]; installed: string[] }, update: Partial<typeof current>) => ({ ...current, ...update }),
    { review: null, busy: false, results: [], installed: [] },
  )
  const { review, busy, results, installed } = state
  const active = bundles.find((bundle) => bundle.id === review)
  const missing = active ? bundleApps(active.apps, catalog).filter((app) => !app.installed && !installed.includes(app.id)) : []

  const install = async () => {
    patch({ busy: true })
    const next: Result[] = []
    for (const app of missing) {
      try {
        await storeApi.install(app, app.scopes)
        next.push({ id: app.id, ok: true })
      } catch {
        next.push({ id: app.id, ok: false })
      }
    }
    patch({ results: [...results.filter((result) => !next.some((entry) => entry.id === result.id)), ...next], installed: [...installed, ...next.filter((result) => result.ok).map((result) => result.id)], busy: false })
    onChanged()
  }

  return (
    <>
      <div className="col-span-full grid gap-3 lg:grid-cols-3">
        {bundles.map((bundle) => {
          const apps = bundleApps(bundle.apps, catalog)
          if (!apps.length) return null
          const complete = apps.every((app) => app.installed || installed.includes(app.id))
          return (
            <Card key={bundle.id} title={t(`admin.store.bundle.${bundle.id}`)} description={t(`admin.store.bundle.${bundle.id}Body`)}>
              <div className="flex flex-wrap items-center gap-2">
                {apps.map((app) => (
                  <span key={app.id} title={app.name} aria-label={app.name}>
                    <ExtensionMark item={app} size={26} />
                  </span>
                ))}
              </div>
              <Button variant="outlined" disabled={complete} onClick={() => patch({ results: [], review: bundle.id })}>
                {complete ? t('admin.store.installedBadge') : t('admin.store.bundle.review')}
              </Button>
            </Card>
          )
        })}
      </div>
      {active ? (
        <Dialog
          open
          onOpenChange={(open) => { if (!open && !busy) patch({ review: null }) }}
          title={t('admin.store.bundle.review')}
          description={t('admin.store.bundle.description')}
          actions={
            <>
              <Button variant="outlined" disabled={busy} onClick={() => patch({ review: null })}>{t('admin.store.permissions.cancel')}</Button>
              <Button variant="filled" disabled={busy || missing.length === 0} onClick={() => void install()}>{t('admin.store.permissions.confirm')}</Button>
            </>
          }
        >
          <div className="flex flex-col gap-3">
            {bundleApps(active.apps, catalog).filter((app) => app.installed && !results.some((r) => r.id === app.id)).map((app) => (
              <p key={app.id} className="text-sm text-muted-foreground">{app.name} · {t('admin.store.installedBadge')}</p>
            ))}
            {missing.map((app) => (
              <div key={app.id}>
                <div className="flex items-center gap-2"><ExtensionMark item={app} size={22} /><strong>{app.name}</strong></div>
                <p className="text-sm text-muted-foreground">{app.scopes.length ? app.scopes.map((scope) => scopeLabel(scope, t)).join(', ') : t('admin.store.permissions.none')}</p>
              </div>
            ))}
            {results.map((result) => <p key={result.id}>{catalog.find((app) => app.id === result.id && app.registryId === 'official')?.name ?? result.id} · {result.ok ? t('admin.store.installedBadge') : t('admin.store.installFailed')}</p>)}
          </div>
        </Dialog>
      ) : null}
    </>
  )
}
