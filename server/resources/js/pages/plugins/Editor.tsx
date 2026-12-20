import { Head } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { PluginEditorPageView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { PluginEditorPage } from '@/features/plugins'

export default function Editor({ view }: { view: PluginEditorPageView }) {
  return (
    <>
      <Head title={`${view.file.name} — ${view.editor.title}`} />
      <PluginEditorPage key={view.file.id} view={view} />
    </>
  )
}

Editor.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
