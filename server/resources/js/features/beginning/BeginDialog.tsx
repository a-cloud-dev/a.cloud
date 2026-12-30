import { useState } from 'react'
import { useT } from '@/i18n'
import { Dialog } from '@/ui/Dialog'
import { Checkbox } from '@/ui/Fields'
import { RadioList } from '@/ui/RadioList'
import { asked, begins } from './asking'
import { keepDefault } from './keepDefault'
import { open, type Giving } from './launch'
import type { Offered } from './offers'

type Props = { offered: readonly Offered[]; given: Parameters<typeof open>[1]; giving: Giving }

const keyOf = ({ app, offer }: Offered) => `${app.id} ${offer.what}`

export function BeginDialog({ offered, given, giving }: Props) {
  const t = useT()
  const [picked, setPicked] = useState<string | null>(null)
  const [always, setAlways] = useState(false)
  const first = offered[0]
  if (!first) return null
  const { what, name } = first.offer
  const isOneKind = offered.every(({ offer }) => offer.what === what)
  const shown = offered.find((one) => keyOf(one) === picked) ?? offered.find(({ app, offer }) => app.id === begins.get()?.defaults[offer.what]) ?? first
  const go = () => {
    asked.set(null)
    if (always && isOneKind) keepDefault(what, shown.app.id, () => open(shown, given, giving))
    else open(shown, given, giving)
  }
  return (
    <Dialog onClose={() => asked.set(null)} title={isOneKind ? name : t('begin.title')} cross="close" width={420} confirm={{ label: t('files.action.open'), run: go }}>
      <div className="flex flex-col gap-3">
        <RadioList
          label={t('files.openWith.apps')}
          value={keyOf(shown)}
          onChange={setPicked}
          options={offered.map((one) => ({ id: keyOf(one), label: isOneKind ? one.app.name : one.offer.name, hint: isOneKind ? undefined : one.app.name }))}
        />
        {isOneKind ? <Checkbox label={t('begin.always', { action: name })} checked={always} onChange={(event) => setAlways(event.target.checked)} /> : null}
      </div>
    </Dialog>
  )
}
