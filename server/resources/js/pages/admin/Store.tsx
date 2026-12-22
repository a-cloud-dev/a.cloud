import { Head } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { ComponentEngineView, PluginStoreView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { ShopPage } from '@/features/plugins'
import { useT } from '@/i18n'

export default function Store({ store, engine }: { store: PluginStoreView; engine: ComponentEngineView }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.store')} />
      <ShopPage store={store} engine={engine} />
    </>
  )
}

Store.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
