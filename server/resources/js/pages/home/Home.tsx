import type { ReactNode } from 'react'
import { Head } from '@inertiajs/react'
import HomeLayout from '@/layouts/HomeLayout'
import { HomePage, type HomeView } from '@/features/home'
import { useT } from '@/i18n'

export default function Home({ home }: { home: HomeView }) {
  const t = useT()
  return (
    <>
      <Head title={t('home.title')} />
      <HomePage home={home} />
    </>
  )
}

Home.layout = (page: ReactNode) => <HomeLayout>{page}</HomeLayout>
