import { useState, type ReactNode } from 'react'
import { isDrawn } from './drawnIcons'
import { Icon } from './Icon'
import { PLUGIN_ICON_GLYPHS } from './pluginIcons'
import { cn } from './shadcn/utils'
import { SIGNAL_TEXT, type Signal } from './theme/signal'
import { Thumbnail } from './Thumbnail'

const SHAPE = 'grid shrink-0 place-items-center overflow-hidden'

type FrameProps = { children: ReactNode; slot: string; large: boolean; filled?: boolean }

export function CoverFrame({ children, slot, large, filled = false }: FrameProps) {
  return (
    <span data-slot={slot} className={cn(SHAPE, large ? 'aspect-4/3 w-full border-b border-border' : 'h-6 w-8 rounded-sm', filled && 'bg-muted')}>
      {children}
    </span>
  )
}

export function CoverPicture({ src, whole = false, large = false }: { src: string | null; whole?: boolean; large?: boolean }) {
  const [broken, setBroken] = useState<string>()
  return (
    <CoverFrame slot="cover-picture" large={large} filled>
      {src === null || broken === src ? null : <Thumbnail src={src} loading="lazy" draggable={false} className={whole ? 'object-contain' : 'object-top'} onError={() => setBroken(src)} />}
    </CoverFrame>
  )
}

export function CoverSign({ icon, signal = 'gray', large = false }: { icon: keyof typeof PLUGIN_ICON_GLYPHS; signal?: Signal; large?: boolean }) {
  const glyph = PLUGIN_ICON_GLYPHS[icon]
  const isColoured = isDrawn(icon)
  return (
    <CoverFrame slot="cover-sign" large={large}>
      {large && !isColoured ? (
        <span className={cn('grid size-12 place-items-center rounded-lg bg-current/12', SIGNAL_TEXT[signal])}>
          <Icon icon={glyph} size={24} />
        </span>
      ) : (
        <span className={cn('inline-flex', SIGNAL_TEXT[signal])}>
          <Icon icon={glyph} size={large ? 56 : 20} />
        </span>
      )}
    </CoverFrame>
  )
}
