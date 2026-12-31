import { useState, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import { httpApi } from '@/http/client'
import { useRequest } from '@/http/useRequest'
import type { CreatedManagerKey, ManagedThing } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { CopyField } from '@/ui/CopyField'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { Checkbox, SelectField, TextField } from '@/ui/Fields'
import { ABILITIES, listOf, offeredAbilities, warningsOf, type OfferedAbility } from './model'

const GROUP = 'm-0 grid min-w-0 gap-1 border-0 p-0'
const LEGEND = 'mb-1 p-0 text-xs font-medium text-muted-foreground'
const DAYS = [30, 90, 365] as const
const FIRST: readonly OfferedAbility[] = ['apps:read', 'apps:write']

const turned = <T,>(chosen: readonly T[], one: T, isOn: boolean): T[] => (isOn ? [...chosen, one] : chosen.filter((other) => other !== one))

type Props = { manager?: string; apps: readonly ManagedThing[]; onClose: () => void }

function Made({ secret, onClose }: { secret: string; onClose: () => void }) {
  const t = useT()
  return (
    <div className="grid gap-3">
      <CopyField label={t('admin.managers.secret')} value={secret} />
      <Callout tone="warning" title={t('admin.managers.secretOnce')}>
        {t('admin.managers.secretHint')}
      </Callout>
      <DialogActions>
        <Button variant="filled" onClick={onClose}>
          {t('common.close')}
        </Button>
      </DialogActions>
    </div>
  )
}

function Tick({ name, label, hint, checked, onChange }: { name: string; label: string; hint: string; checked?: boolean; onChange?: (isOn: boolean) => void }) {
  return (
    <div>
      <Checkbox label={label} name={name} checked={checked} onChange={onChange ? (event) => onChange(event.target.checked) : undefined} />
      <p className="pl-6 text-sm text-muted-foreground">{hint}</p>
    </div>
  )
}

function Abilities({ isForAllApps, chosen, onChange }: { isForAllApps: boolean; chosen: readonly OfferedAbility[]; onChange: (chosen: OfferedAbility[]) => void }) {
  const t = useT()
  const warnings = warningsOf(chosen)
  return (
    <fieldset className={GROUP}>
      <legend className={LEGEND}>{t('admin.managers.may')}</legend>
      {offeredAbilities(isForAllApps).map((ability) => {
        const { label, hint } = ABILITIES[ability]
        return <Tick key={ability} name={ability} label={t(label)} hint={t(hint)} checked={chosen.includes(ability)} onChange={(isOn) => onChange(turned(chosen, ability, isOn))} />
      })}
      {warnings.length > 0 ? (
        <Callout className="mt-1">
          {warnings.map((warning) => (
            <p key={warning}>{t(warning)}</p>
          ))}
        </Callout>
      ) : null}
    </fieldset>
  )
}

export function NewKeyDialog({ manager, apps, onClose }: Props) {
  const t = useT()
  const { result: made, error, busy, run } = useRequest<CreatedManagerKey>()
  const [named, setNamed] = useState<readonly string[] | null>(null)
  const [chosen, setChosen] = useState<readonly OfferedAbility[]>(FIRST)
  const isForAllApps = named === null
  const allowed = offeredAbilities(isForAllApps)
  const abilities = chosen.filter((one) => allowed.includes(one))
  const isReady = abilities.length > 0 && (isForAllApps || named.length > 0)

  function submit(event: FormEvent<HTMLFormElement>): void {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    const text = (field: string) => String(data.get(field) ?? '').trim()
    void run(async () => {
      const created = await httpApi.createManagerKey({
        manager: manager ?? text('manager'),
        name: text(manager === undefined ? 'manager' : 'name'),
        abilities,
        networks: listOf(text('networks')),
        apps: [...(named ?? [])],
        takesOver: data.get('takesOver') !== null,
        days: Number(text('days')),
      })
      router.reload({ only: ['managers'] })
      return created
    })
  }

  return (
    <Dialog onClose={onClose} title={t(made ? 'admin.managers.made' : 'admin.managers.new')} description={made ? undefined : t('admin.managers.newLead')} width={560}>
      {made ? (
        <Made secret={made.secret} onClose={onClose} />
      ) : (
        <form onSubmit={submit} className="grid gap-4">
          {error ? <Callout tone="warning">{error}</Callout> : null}
          {manager === undefined ? <TextField name="manager" label={t('admin.managers.manager')} helper={t('admin.managers.managerHint')} pattern="[a-z0-9\-]{1,48}" required autoComplete="off" /> : <TextField name="name" label={t('admin.managers.name')} helper={t('admin.managers.nameHint')} maxLength={64} required autoComplete="off" />}
          <SelectField label={t('admin.managers.apps')} value={isForAllApps ? 'all' : 'named'} onChange={(event) => setNamed(event.target.value === 'all' ? null : [])}>
            <option value="all">{t('admin.managers.allApps')}</option>
            <option value="named">{t('admin.managers.namedApps')}</option>
          </SelectField>
          {isForAllApps ? null : (
            <fieldset className={GROUP}>
              <legend className={LEGEND}>{t('admin.managers.namedApps')}</legend>
              {apps.map(({ id, name }) => (
                <Checkbox key={id} label={name} checked={named.includes(id)} onChange={(event) => setNamed(turned(named, id, event.target.checked))} />
              ))}
            </fieldset>
          )}
          <Abilities isForAllApps={isForAllApps} chosen={abilities} onChange={setChosen} />
          <Tick name="takesOver" label={t('admin.managers.takesOver')} hint={t('admin.managers.takesOverHint')} />
          <TextField name="networks" label={t('admin.managers.networks')} helper={t('admin.managers.networksHint')} autoComplete="off" />
          <SelectField name="days" label={t('admin.managers.lasts')} defaultValue="90">
            {DAYS.map((days) => (
              <option key={days} value={days}>
                {t('admin.managers.days', { n: days })}
              </option>
            ))}
          </SelectField>
          <DialogActions>
            <Button onClick={onClose}>{t('common.cancel')}</Button>
            <Button type="submit" variant="filled" disabled={busy || !isReady}>
              {t('admin.managers.create')}
            </Button>
          </DialogActions>
        </form>
      )}
    </Dialog>
  )
}
