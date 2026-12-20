import { Head } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { PluginStoreView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { ShopPage } from '@/features/plugins'
import { useT } from '@/i18n'

export default function Store({ store }: { store: PluginStoreView }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.store.title')} />
      <ShopPage store={store} />
    </>
  )
}

Store.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
