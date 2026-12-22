import type { ReactNode } from 'react'
import { usePage } from '@inertiajs/react'
import type { Json } from '@a-cloud/ui/protocol'
import { useLocale } from '@/i18n/locale'
import SuiteLayout from '@/layouts/SuiteLayout'
import { RemoteView } from '@/remote/host/RemoteView'
import type { PluginRef } from '@/remote/host/session'

type Props = { plugin: PluginRef; view: string; data: Json; files?: Record<string, string> }

export default function View({ plugin, view, data, files }: Props) {
  const { errors } = usePage().props
  const locale = useLocale()
  return <RemoteView key={`${plugin.id}:${view}`} plugin={plugin} shown={{ view, data, errors, locale, files }} />
}

View.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
