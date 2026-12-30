import type { enBegin } from '../en/begin'

export const deBegin: Record<keyof typeof enBegin, string> = {
  'begin.title': 'Weiter mit',
  'begin.always': 'Für „{action}“ immer diese App verwenden',
  'begin.from': 'Aus {name}',
  'begin.line': '{app} · {from}',
  'begin.in': '{action} in {app}',
  'begin.back': 'Zurück zu {name}',
  'begin.none': 'Keine App hier nimmt das an',
  'begin.menu': 'Weiter mit',
  'begin.tooMuch.people': 'Zu viele Personen: Höchstens 50 können mitgehen.',
  'begin.tooMuch.files': 'Zu viele Dateien: Höchstens 20 können mitgehen.',
  'begin.tooMuch.size': 'Das ist zu viel zum Mitnehmen. Wähle weniger aus.',
  'begin.lost': 'Was du mitnehmen wolltest, ist nicht angekommen. Geh zurück und versuche es noch einmal.',
  'begin.refused': 'Die Datei konnte nicht übergeben werden. Versuche es noch einmal oder entferne sie.',
  'begin.files': 'Dateien',
  'begin.files.linked': '{name} kann diese Datei öffnen, wenn du sendest oder speicherst.',
  'begin.files.linkedMany': '{name} kann diese Dateien öffnen, wenn du sendest oder speicherst.',
  'begin.files.copied': '{name} bekommt eine Kopie, wenn du sendest oder speicherst.',
  'begin.files.copiedMany': '{name} bekommt Kopien, wenn du sendest oder speicherst.',
}
