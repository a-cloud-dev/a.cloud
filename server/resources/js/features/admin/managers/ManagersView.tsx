import { useState } from 'react'
import { FileCogIcon, PlusIcon } from 'lucide-react'
import type { EndedManagement, ManagedThing, ManagerView, StopLeftBehind } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'
import { EndedManagements } from './EndedManagements'
import { ManagerCard } from './ManagerCard'
import { NewKeyDialog } from './NewKeyDialog'
import { StopsLeftBehind } from './StopsLeftBehind'

type Props = { managers: readonly ManagerView[]; apps: readonly ManagedThing[]; stops: readonly StopLeftBehind[]; ended: readonly EndedManagement[] }

export function ManagersView({ managers, apps, stops, ended }: Props) {
  const t = useT()
  const [isMaking, setMaking] = useState(false)
  const make = (
    <Button variant="filled" icon={PlusIcon} onClick={() => setMaking(true)}>
      {t('admin.managers.new')}
    </Button>
  )
  return (
    <Page title={t('admin.managers.title')} lead={t('admin.managers.lead')} actions={managers.length > 0 ? make : undefined}>
      <div className="flex flex-col gap-6">
        {managers.length === 0 ? <Empty icon={FileCogIcon} title={t('admin.managers.none')} body={t('admin.managers.noneBody')} action={make} /> : null}
        {managers.map((manager) => (
          <ManagerCard key={manager.id} manager={manager} apps={apps} />
        ))}
        {stops.length > 0 ? <StopsLeftBehind stops={stops} /> : null}
        {ended.length > 0 ? <EndedManagements ended={ended} /> : null}
      </div>
      {isMaking ? <NewKeyDialog apps={apps} onClose={() => setMaking(false)} /> : null}
    </Page>
  )
}
