import { ImageIcon } from 'lucide-react'
import { Frame } from '../Box'
import { Button } from '../Button'
import { BlockList } from './BlockList'
import { SURFACE } from './contrast'
import { bounded } from './limits'
import type { RichBlock, RichImages } from './types'

export type SheetProps = {
  blocks: readonly RichBlock[]
  images?: RichImages
  onShowRemote?: () => void
  texts: { hidden: string; show: string; cut: string }
}

export function Sheet({ blocks, images, onShowRemote, texts, theme }: SheetProps & { theme: 'light' | 'dark' }) {
  const shown = bounded(blocks)
  return (
    <div data-slot="rich-document" className="flex flex-col gap-2 print:[print-color-adjust:exact]">
      {images && images.count > 0 && !images.shown ? (
        <Frame tone="muted" className="flex items-center gap-2 px-3 py-1.5 text-sm text-muted-foreground print:hidden">
          <ImageIcon className="size-4 shrink-0" />
          <span className="flex-1">{texts.hidden}</span>
          <Button compact variant="outlined" onClick={onShowRemote}>
            {texts.show}
          </Button>
        </Frame>
      ) : null}
      <BlockList blocks={shown.blocks} env={{ theme, background: SURFACE[theme], proxy: images?.shown ? images.proxy : null }} />
      {shown.cut ? (
        <p role="note" className="text-sm text-subtle">
          {texts.cut}
        </p>
      ) : null}
    </div>
  )
}
