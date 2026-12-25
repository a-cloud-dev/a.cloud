import type { ReactNode } from 'react'
import { router, usePage } from '@inertiajs/react'
import type { Json } from '@a-cloud/ui/protocol'
import { GettingReady, NeedsUpdate } from '@/features/plugins/light'
import { useLocale } from '@/i18n/locale'
import SuiteLayout from '@/layouts/SuiteLayout'
import { NamedByFrame } from '@/remote/host/named'
import { RemoteView } from '@/remote/host/RemoteView'
import type { PluginRef } from '@/remote/host/session'
import { useFollowing } from '@/ui/hooks/useFollowing'
import { later } from '@/ui/timers'
import { follow, type Watching } from '@/http/changes'
import { liveRooms } from '@/http/liveRooms'

type Shown = { plugin: PluginRef; view: string; data: Json; files?: Record<string, string>; watching?: Watching | null }

type Props = Shown | { preparing: string } | { outdated: string }

const loadAgain = (only: readonly string[] | null) =>
  new Promise<void>((resolve) => {
    router.reload({ only: only?.map((name) => `data.${name}`) ?? ['data'], preserveErrors: true, onFinish: () => resolve() })
  })

export default function View(props: Props) {
  if ('preparing' in props) return <GettingReady plugin={props.preparing} />
  if ('outdated' in props) return <NeedsUpdate plugin={props.outdated} />
  return <Installed {...props} />
}

function Installed({ plugin, view, data, files, watching }: Shown) {
  useFollowing(watching?.key, watching, (address) => follow(address, loadAgain, later, liveRooms))
  const { errors } = usePage().props
  const locale = useLocale()
  return (
    <NamedByFrame value>
      <RemoteView key={`${plugin.id}:${view}`} plugin={plugin} shown={{ view, data, errors, locale, files }} />
    </NamedByFrame>
  )
}

View.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
