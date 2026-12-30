import { usePage } from '@inertiajs/react'
import { keepDefault } from '@/features/beginning/light'
import { useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { SelectField } from '@/ui/Fields'

export function DefaultBegins() {
  const t = useT()
  const { begins } = usePage().props
  const offered = (begins?.apps ?? []).flatMap(({ id, name, offers }) => offers.map((offer) => ({ id, name, offer })))
  const kinds = [...new Set(offered.map(({ offer }) => offer.what))].map((what) => offered.filter(({ offer }) => offer.what === what)).filter((kind) => kind.length > 1)
  if (kinds.length === 0) return null
  return (
    <Card title={t('account.begins')}>
      <div className="flex flex-col gap-3">
        {kinds.flatMap((kind) => {
          const first = kind[0]?.offer
          if (!first) return []
          return (
            <SelectField key={first.what} label={first.name} value={begins?.defaults[first.what] ?? ''} onChange={(event) => keepDefault(first.what, event.target.value === '' ? null : event.target.value)}>
              <option value="">{t('account.begins.ask')}</option>
              {kind.map(({ id, name }) => (
                <option key={id} value={id}>
                  {name}
                </option>
              ))}
            </SelectField>
          )
        })}
      </div>
    </Card>
  )
}
