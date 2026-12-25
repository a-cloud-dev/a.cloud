import type { ReactNode } from 'react'
import { usePage } from '@inertiajs/react'
import type { Json } from '@a-cloud/ui/protocol'
import { GettingReady, NeedsUpdate } from '@/features/plugins/light'
import { useStoredLocale } from '@/i18n/locale'
import SuiteLayout from '@/layouts/SuiteLayout'
import { NamedByFrame } from '@/remote/host/named'
import { RemoteView } from '@/remote/host/RemoteView'
import type { PluginRef } from '@/remote/host/session'
import { usePluginPage } from '@/remote/host/usePluginPage'
import type { Watching } from '@/http/changes'

type Shown = { plugin: PluginRef; view: string; data: Json; files?: Record<string, string>; watching?: Watching | null }

type Props = Shown | { preparing: string } | { outdated: string }

export default function View(props: Props) {
  if ('preparing' in props) return <GettingReady plugin={props.preparing} />
  if ('outdated' in props) return <NeedsUpdate plugin={props.outdated} />
  return <Installed {...props} />
}

function Installed({ plugin, view, data, files, watching }: Shown) {
  usePluginPage({ plugin, files, watching })
  const { errors } = usePage().props
  const locale = useStoredLocale()
  return (
    <NamedByFrame value>
      <RemoteView key={`${plugin.id}:${view}`} plugin={plugin} shown={{ view, data, errors, locale, files }} />
    </NamedByFrame>
  )
}

View.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
