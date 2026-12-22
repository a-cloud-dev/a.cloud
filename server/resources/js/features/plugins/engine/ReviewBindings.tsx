import type { ComponentBindingView, ComponentProviderView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { StatusChip } from '@/ui/kit'
import type { EngineActions } from './useEngineActions'

type Props = { bindings: ComponentBindingView[]; names: ReadonlyMap<string, string>; actions: EngineActions }

export function ReviewBindings({ bindings, names, actions }: Props) {
  const t = useT()
  if (bindings.length === 0) return <p className="text-sm text-muted-foreground">{t('admin.engine.review.noBindings')}</p>
  const nameOf = (plugin: string) => names.get(plugin) ?? plugin

  const approve = (binding: ComponentBindingView, provider: ComponentProviderView) =>
    actions.run('put', '/admin/plugins/components/approvals', {
      consumer: binding.consumer,
      consumerDigest: binding.consumerDigest,
      interface: binding.interface,
      provider: provider.plugin,
      providerDigest: provider.digest,
      approved: true,
    })

  return (
    <ul className="divide-y divide-border">
      {bindings.map((binding) => (
        <li key={`${binding.consumer}:${binding.interface}`} className="grid gap-1 py-2">
          <p className="flex flex-wrap items-center gap-2 text-sm">
            <span className="font-medium">{nameOf(binding.consumer)}</span>
            <code className="break-all font-mono text-xs">{binding.interface}</code>
            {binding.required ? <StatusChip tone="neutral" label={t('admin.engine.review.needed')} /> : null}
          </p>
          {binding.providers.length === 0 ? <p className="text-sm text-muted-foreground">{t('admin.engine.review.noProvider')}</p> : null}
          {binding.providers.map((provider) => {
            const what = t('admin.engine.review.uses', { consumer: nameOf(binding.consumer), provider: nameOf(provider.plugin), version: provider.version })
            return (
              <div key={provider.digest} className="flex flex-wrap items-center justify-between gap-2">
                <span className="min-w-0 text-sm">{what}</span>
                {provider.approved ? (
                  <StatusChip tone="success" label={t('admin.engine.approved')} />
                ) : (
                  <Button variant="outlined" compact disabled={actions.busy} aria-label={t('admin.engine.approveNamed', { what })} onClick={() => approve(binding, provider)}>
                    {t('admin.engine.approve')}
                  </Button>
                )}
              </div>
            )
          })}
        </li>
      ))}
    </ul>
  )
}
