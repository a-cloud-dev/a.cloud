import { Head, usePage } from '@inertiajs/react'
import { nameAt } from '@/http/refused'
import { PageTitle } from '@/ui/PageHead'
import { leaveTo } from '@/ui/dom/leave'
import { Button } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { useT } from '@/i18n'
import { errorCopy } from './errorCopy'
import { CircleAlertIcon } from 'lucide-react'

type Props = { error?: { status: number; message: string; busy?: boolean } }

export default function Error({ error = { status: 500, message: '' } }: Props) {
  const t = useT()
  const { url, props } = usePage()
  const copy = errorCopy(error, Boolean(props.me), new URL(url, 'http://local').pathname)
  return (
    <>
      <Head title={`${error.status}`} />
      <main className="grid min-h-dvh place-items-center bg-background px-4 text-foreground">
        <div role="alert" className="grid max-w-sm justify-items-center gap-2 text-center">
          <span className="text-muted-foreground">
            <Icon icon={CircleAlertIcon} size={24} />
          </span>
          <PageTitle>{t(copy.title, { name: nameAt(url, props) })}</PageTitle>
          <p className="text-sm text-muted-foreground">{t(copy.body)}</p>
          <div className="flex flex-wrap justify-center gap-2 pt-2">
            {copy.again ? (
              <Button variant="filled" onClick={() => leaveTo(url)}>
                {t('error.again')}
              </Button>
            ) : null}
            {copy.home ? (
              <Button variant={copy.again ? 'text' : 'filled'} href="/files">
                {t('error.home')}
              </Button>
            ) : null}
          </div>
        </div>
      </main>
    </>
  )
}
