import { Head } from '@inertiajs/react'
import { lazy, Suspense } from 'react'
import { isHeadlessDesign } from '@/apps/designEngine'
import type { ReactNode } from 'react'
import type { PluginEditorPageView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { PluginEditorPage } from '@/features/plugins'

const NativeDesignPage = lazy(() => import('@/features/design/light').then((design) => ({ default: design.NativeDesignPage })))

export default function Editor({ view }: { view: PluginEditorPageView }) {
  return (
    <>
      <Head title={`${view.file.name} — ${view.editor.title}`} />
      {isHeadlessDesign(view.editor) ? (
        <Suspense fallback={null}><NativeDesignPage key={view.file.id} view={view} /></Suspense>
      ) : <PluginEditorPage key={view.file.id} view={view} />}
    </>
  )
}

Editor.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
