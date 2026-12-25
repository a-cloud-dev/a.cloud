import type { SsoButton } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { leaveTo } from '@/ui/dom/leave'

export function SsoButtons({ providers }: { providers: SsoButton[] }) {
  const t = useT()
  return (
    <div className="grid gap-2">
      {providers.map((provider) => (
        <Button key={provider.slug} variant="outlined" block onClick={() => leaveTo(`/auth/sso/${provider.slug}/redirect`)}>
          {t('sso.continue', { name: provider.label })}
        </Button>
      ))}
    </div>
  )
}
