import { askConfirmation } from '@/http/confirmation'
import { identityApi } from '@/http/identity'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { leaveTo } from '@/ui/dom/leave'
import { DownloadIcon } from 'lucide-react'

export function ExportButton({ href }: { href: string }) {
  const t = useT()
  const load = () => leaveTo(href)
  const ask = () => identityApi.confirmationMethods().then(({ fresh }) => (fresh ? load() : askConfirmation(load)), load)
  return (
    <Button variant="outlined" icon={DownloadIcon} onClick={() => void ask()}>
      {t('audit.export')}
    </Button>
  )
}
