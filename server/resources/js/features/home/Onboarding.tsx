import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { FileUpIcon, MonitorSmartphoneIcon } from 'lucide-react'

export function Onboarding() {
  const t = useT()
  return (
    <section aria-labelledby="home-start" className="max-w-160">
      <h2 id="home-start" className="mb-1 text-base font-semibold">
        {t('home.start.title')}
      </h2>
      <p className="mb-4 text-sm text-muted-foreground">{t('home.start.lead')}</p>
      <div className="flex flex-wrap gap-2">
        <Button variant="filled" icon={FileUpIcon} href="/files">
          {t('home.start.upload')}
        </Button>
        <Button variant="neutral" icon={MonitorSmartphoneIcon} href="/account/apps">
          {t('home.start.phone')}
        </Button>
      </div>
    </section>
  )
}
