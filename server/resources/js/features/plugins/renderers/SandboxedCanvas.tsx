import { useRef } from 'react'
import { router } from '@inertiajs/react'
import type { PluginActionResponse } from '@/types/api'
import { call } from '@/http/client'
import { Frame } from '@/ui/Box'
import { useCanvasBridge } from '@/ui/hooks/usePluginBridge'
import { pluginAssetUrl } from '@/ui/hooks/pluginLinks'
import { notify } from '@/ui/hooks/snackbar'

type Props = {
  pluginId: string
  pluginVersion: string
  entry: string
  title: string
  heightClass?: string
  fullBleed?: boolean
}

export function SandboxedCanvas({ pluginId, pluginVersion, entry, title, heightClass = 'h-96', fullBleed = false }: Props) {
  const iframeRef = useRef<HTMLIFrameElement | null>(null)
  const src = pluginAssetUrl(pluginId, pluginVersion, entry) ?? 'about:blank'
  const { pushTheme } = useCanvasBridge(
    iframeRef,
    (action, payload) => call<PluginActionResponse>('post', `/plugins/${encodeURIComponent(pluginId)}/action`, { action, payload }),
    (href) => router.visit(href),
    (message) => notify(message),
  )

  const frame = (
    <iframe
      ref={iframeRef}
      src={src}
      title={title}
      sandbox="allow-scripts"
      referrerPolicy="no-referrer"
      onLoad={pushTheme}
      className={fullBleed ? 'min-h-0 w-full flex-1 border-0 bg-background' : `w-full border-0 bg-background ${heightClass}`}
    />
  )

  if (fullBleed) {
    return <div className="flex h-full min-h-0 flex-1 flex-col">{frame}</div>
  }

  return (
    <Frame tone="card" className="overflow-hidden">
      {frame}
    </Frame>
  )
}
