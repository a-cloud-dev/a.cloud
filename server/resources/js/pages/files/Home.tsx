import { Head } from '@inertiajs/react'
import SuiteLayout from '@/layouts/SuiteLayout'
import { FilesHome, type FilesHomeProps } from '@/features/files'
import { useT } from '@/i18n'

export default function Home({ home }: { home: FilesHomeProps }) {
  const t = useT()
  return (
    <>
      <Head title={t('nav.home')} />
      <FilesHome home={home} />
    </>
  )
}

Home.layout = SuiteLayout
