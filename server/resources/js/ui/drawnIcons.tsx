import { forwardRef } from 'react'
import type { FileType } from '@a-cloud/ui/filebar'
import type { LucideIcon, LucideProps } from 'lucide-react'
import documentMark from './marks/document.svg'
import pdfMark from './marks/pdf.svg'
import presentationMark from './marks/presentation.svg'
import spreadsheetMark from './marks/spreadsheet.svg'

const drawn = (src: string): LucideIcon =>
  forwardRef<SVGSVGElement, Omit<LucideProps, 'ref'>>(function DrawnIcon({ size, className }, _ref) {
    return <img src={src} alt="" draggable={false} width={size} height={size} className={className} style={{ flex: 'none' }} />
  })

export const DRAWN_ICONS = {
  document: drawn(documentMark),
  spreadsheet: drawn(spreadsheetMark),
  presentation: drawn(presentationMark),
  pdf: drawn(pdfMark),
} satisfies Partial<Record<FileType, LucideIcon>>

export const isDrawn = (icon: string): boolean => icon in DRAWN_ICONS
