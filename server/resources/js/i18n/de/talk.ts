import type { enTalk } from '../en/talk'

export const deTalk: Record<keyof typeof enTalk, string> = {
  'plugin.comment.edited': 'bearbeitet',
  'emoji.choose': 'Emoji wählen',
  'emoji.all': 'Emojis',
  'emoji.find': 'Emoji suchen',
  'emoji.none': 'Kein Emoji gefunden',
  'emoji.react': 'Reagieren',
  'emoji.given': '{sign} {count}: {people}',
}
