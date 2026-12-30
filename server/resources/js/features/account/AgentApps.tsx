import type { AgentAppInput, AgentAppOption } from '@/types/api'
import { useT } from '@/i18n'
import { kindWords } from '@/i18n/readingKinds'
import { AppMark } from '@/ui/AppMark'
import { Checkbox } from '@/ui/Fields'

type Props = { apps: AgentAppOption[]; chosen: AgentAppInput[]; canWrite: boolean; onChange: (chosen: AgentAppInput[]) => void }

export function AgentApps({ apps, chosen, canWrite, onChange }: Props) {
  const t = useT()
  if (apps.length === 0) return null
  const without = (id: string) => chosen.filter((app) => app.id !== id)
  return (
    <fieldset className="grid gap-1">
      <legend className="text-xs font-medium text-muted-foreground">{t('account.agents.apps')}</legend>
      <p className="text-sm text-muted-foreground">{t('account.agents.appsHint')}</p>
      {apps.map((app) => {
        const choice = chosen.find((other) => other.id === app.id)
        return (
          <div key={app.id} role="group" aria-label={app.name} className="flex flex-wrap items-center gap-3">
            <AppMark src={app.logo} />
            <span className="min-w-32 flex-1">{app.name}</span>
            <Checkbox label={t('account.agents.mayRead')} checked={choice !== undefined} onChange={() => onChange(choice ? without(app.id) : [...chosen, { id: app.id, mayWrite: false }])} />
            {app.canWrite ? (
              <Checkbox label={t('account.agents.mayChange')} disabled={!canWrite || !choice} checked={canWrite && (choice?.mayWrite ?? false)} onChange={() => onChange([...without(app.id), { id: app.id, mayWrite: !choice?.mayWrite }])} />
            ) : null}
            {app.readsAll.length > 0 ? <p className="basis-full text-sm text-muted-foreground">{t('account.agents.readsAll', { name: app.name, kinds: kindWords(t, app.readsAll) })}</p> : null}
          </div>
        )
      })}
    </fieldset>
  )
}
