import { insertDue, insertEmbed, insertStatus } from '../blocks/blocks'
import { setLink } from '../commands/marks'
import type { Command } from 'prosemirror-state'
import type { TextEngine } from '../engine/TextEngine'
import { DueDialog } from './DueDialog'
import { EmbedDialog } from './EmbedDialog'
import { LinkDialog } from './LinkDialog'
import { StatusDialog } from './StatusDialog'
import type { RichSources } from './hits'

export type OpenDialog = 'link' | 'status' | 'due' | 'file' | 'issue' | null

type Props = { open: OpenDialog; engine: TextEngine; link: string | null; sources: Partial<RichSources>; onClose: () => void }

export function Dialogs({ open, engine, link, sources, onClose }: Props) {
  const apply = (command: Command) => {
    engine.exec(command)
    onClose()
  }
  switch (open) {
    case null:
      return null
    case 'link':
      return <LinkDialog initial={link ?? ''} canRemove={link !== null} onApply={(href) => apply(setLink(href))} onRemove={() => apply(setLink(null))} onClose={onClose} />
    case 'due':
      return <DueDialog lang={engine.lang} onApply={(date) => apply(insertDue(date))} onClose={onClose} />
    case 'status':
      return <StatusDialog onApply={(text, color) => apply(insertStatus(text, color, null))} onClose={onClose} />
    case 'file':
    case 'issue':
      return <EmbedDialog kind={open} sources={sources} onPick={(embed) => apply(insertEmbed(embed.name, embed.attrs))} onClose={onClose} />
  }
}
