import { Head } from '@inertiajs/react'
import type { SsoConfirmView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { ConfirmSsoView } from '@/features/sso'
import { useT } from '@/i18n'

export default function ConfirmSso({ link }: { link: SsoConfirmView }) {
  const t = useT()
  return (
    <>
      <Head title={t('sso.confirm.title')} />
      <ConfirmSsoView link={link} />
    </>
  )
}

ConfirmSso.layout = SuiteLayout
