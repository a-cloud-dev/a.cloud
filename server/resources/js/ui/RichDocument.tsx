import { useMediaQuery } from './hooks/useMediaQuery'
import { useResolvedTheme } from './hooks/useResolvedTheme'
import { Sheet, type SheetProps } from './richDocument/Sheet'

export type { RichBlock, RichCell, RichImage, RichImages, RichLength, RichSpan, RichTable } from './richDocument/types'

export type RichDocumentProps = SheetProps

export function RichDocument(props: RichDocumentProps) {
  const theme = useResolvedTheme()
  const printing = useMediaQuery('print')
  return <Sheet {...props} theme={printing ? 'light' : theme} />
}
