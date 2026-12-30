import type { enTalk } from '../en/talk'

export const deTalk: Record<keyof typeof enTalk, string> = {
  'choice.find': 'Suchen oder neu anlegen',
  'choice.look': 'Suchen',
  'choice.create': '„{name}“ anlegen',
  'plugin.comment.edited': 'bearbeitet',
  'emoji.choose': 'Emoji wählen',
  'emoji.all': 'Emojis',
  'emoji.find': 'Emoji suchen',
  'emoji.none': 'Kein Emoji gefunden',
  'emoji.react': 'Reagieren',
  'emoji.given': '{sign} {count}: {people}',
}
