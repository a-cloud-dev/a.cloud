import { useRef, useState } from 'react'
import { BoldIcon, ImageIcon, ItalicIcon, LinkIcon, ListIcon, QuoteIcon } from 'lucide-react'
import { IconButton } from './Button'
import { FilePicker } from './FilePicker'
import type { LucideIcon } from './Icon'
import { inserted, prefixed, wrapped, writeText, type TextEdit } from './hooks/textSelection'
import { InlineInput } from './kit'
import { NameField } from './NameField'

export type TextFormat = 'bold' | 'italic' | 'link' | 'list' | 'quote' | 'image'

export type TextAreaProps = {
  label: string
  value: string
  onChange: (value: string, image?: File) => void
  formats?: readonly TextFormat[]
  images?: number
  imageLimit?: number
  minHeight?: number
  autoFocus?: boolean
  texts: { toolbar: string; linkPrompt: string; linkSave: string; linkCancel: string; linkText: string; boldText: string; italicText: string } & Record<TextFormat, string>
}

const ICONS: Record<TextFormat, LucideIcon> = { bold: BoldIcon, italic: ItalicIcon, link: LinkIcon, list: ListIcon, quote: QuoteIcon, image: ImageIcon }

export function TextArea({ label, value, onChange, formats = [], images = 0, imageLimit = 10, minHeight = 240, autoFocus = false, texts }: TextAreaProps) {
  const field = useRef<HTMLTextAreaElement>(null)
  const [linking, setLinking] = useState(false)
  const picker = useRef<HTMLInputElement>(null)

  const apply = (make: (element: HTMLTextAreaElement) => TextEdit, image?: File) => {
    const element = field.current
    if (!element) return
    const edit = make(element)
    writeText(element, () => onChange(edit.value, image), edit.start, edit.end)
    element.focus()
  }

  const link = (address: string) => {
    setLinking(false)
    apply((element) => wrapped(element, '[', `](${address})`, texts.linkText))
  }
  const leaveLink = () => {
    setLinking(false)
    field.current?.focus()
  }

  const picture = (list: FileList) => {
    const file = list[0]
    if (file) apply((element) => inserted(element, `![${file.name}](inline:${images + 1})`), file)
  }

  const run: Record<TextFormat, () => void> = {
    bold: () => apply((element) => wrapped(element, '**', '**', texts.boldText)),
    italic: () => apply((element) => wrapped(element, '*', '*', texts.italicText)),
    link: () => setLinking(true),
    list: () => apply((element) => prefixed(element, '- ')),
    quote: () => apply((element) => prefixed(element, '> ')),
    image: () => picker.current?.click(),
  }

  return (
    <>
      {formats.length > 0 ? (
        <div role="toolbar" aria-label={texts.toolbar} data-typing-area className="flex items-center gap-0.5 border-b border-border px-2 py-1">
          {formats.map((format) => (
            <IconButton key={format} small icon={ICONS[format]} label={texts[format]} disabled={format === 'image' && images >= imageLimit} onClick={() => run[format]()} />
          ))}
          {formats.includes('image') ? <FilePicker ref={picker} onFiles={picture} accept="image/png,image/jpeg,image/gif,image/webp" /> : null}
        </div>
      ) : null}
      {linking ? (
        <div className="flex border-b border-border px-2 py-1">
          <NameField icon={LinkIcon} label={texts.linkPrompt} initial="https://" selectTo={0} saveLabel={texts.linkSave} cancelLabel={texts.linkCancel} onSave={link} onCancel={leaveLink} />
        </div>
      ) : null}
      <InlineInput multiline textareaRef={field} variant="plain" label={label} value={value} onChange={(event) => onChange(event.target.value)} height={minHeight} autoFocus={autoFocus} />
    </>
  )
}
