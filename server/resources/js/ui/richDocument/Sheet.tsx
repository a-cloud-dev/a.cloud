import { ImageIcon } from 'lucide-react'
import { Frame } from '../Box'
import { Button } from '../Button'
import { Disclosure } from '../Disclosure'
import { BlockList } from './BlockList'
import { SURFACE } from './contrast'
import { bounded } from './limits'
import { segments } from './quotes'
import type { RichBlock, RichImages } from './types'

export type SheetProps = {
  blocks: readonly RichBlock[]
  images?: RichImages
  onShowRemote?: () => void
  onAlwaysShowRemote?: () => void
  cut?: boolean
  texts: { hidden: string; show: string; cut: string; always?: string; quoted?: string }
}

export function Sheet({ blocks, images, onShowRemote, onAlwaysShowRemote, cut, texts, theme }: SheetProps & { theme: 'light' | 'dark' }) {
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
          {onAlwaysShowRemote && texts.always ? (
            <Button compact variant="text" onClick={onAlwaysShowRemote}>
              {texts.always}
            </Button>
          ) : null}
        </Frame>
      ) : null}
      {segments(shown.blocks, texts.quoted !== undefined).map((segment, index) => {
        const list = <BlockList blocks={segment.blocks} env={{ theme, background: SURFACE[theme], proxy: images?.shown ? images.proxy : null }} />
        return segment.quoted ? (
          <Disclosure key={index} title={texts.quoted ?? ''}>
            {list}
          </Disclosure>
        ) : (
          <div key={index}>{list}</div>
        )
      })}
      {shown.cut || cut ? (
        <p role="note" className="text-sm text-subtle">
          {texts.cut}
        </p>
      ) : null}
    </div>
  )
}
