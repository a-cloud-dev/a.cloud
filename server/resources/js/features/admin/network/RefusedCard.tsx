import { useForm } from '@inertiajs/react'
import { SaveIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { TextField } from '@/ui/Fields'
import { notify } from '@/ui/dom/snackbar'
import { listed, storedNetwork } from './network'

const draftOf = (refused: readonly string[]) => ({ refused: refused.join(', ') })

export function RefusedCard({ refused }: { refused: readonly string[] }) {
  const t = useT()
  const { data, setData, transform, put, errors, processing } = useForm(draftOf(refused))

  const save = () => {
    transform((draft) => ({ refused: listed(draft.refused) }))
    put('/admin/network/refused', {
      preserveScroll: true,
      onSuccess: (page) => {
        const stored = storedNetwork(page)
        if (stored) setData(draftOf(stored.refused))
        notify(t('admin.network.refusedSaved'))
      },
    })
  }

  return (
    <Card title={t('admin.network.refused')} description={t('admin.network.refusedBody')}>
      <div className="flex flex-col gap-4">
        <TextField
          label={t('admin.network.refusedNetworks')}
          value={data.refused}
          helper="203.0.113.0/24, 2001:db8:12::/48"
          error={errors.refused ? t('admin.network.refusedFailed') : null}
          onChange={(event) => setData({ refused: event.target.value })}
        />
        <div className="flex justify-end">
          <Button variant="filled" icon={SaveIcon} disabled={processing} onClick={save}>
            {t('admin.network.saveRefused')}
          </Button>
        </div>
      </div>
    </Card>
  )
}
