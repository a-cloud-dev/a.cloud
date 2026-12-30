import type { enKit } from '../en/kit'

export const deKit: Record<keyof typeof enKit, string> = {
  'folders.path': 'Ordnerpfad',
  'folders.list': 'Ordner',
  'folders.new': 'Neuer Ordner',
  'folders.name': 'Name des Ordners',
  'folders.untitled': 'Unbenannter Ordner',
  'folders.none': 'Hier gibt es keine Ordner',
  'folders.open': '{name} öffnen',
  'size.unlimited': 'Ohne Grenze',
  'size.invalid': 'Gib eine Zahl über 0 ein oder lass das Feld leer',
  'size.unit': 'Einheit',
  'plugin.file.inFiles': 'In Dateien öffnen',
  'plugin.list.in': 'Einrücken',
  'plugin.list.out': 'Ausrücken',
  'plugin.file.made': 'Deine Datei wird erstellt. Der Download startet von selbst.',
}
