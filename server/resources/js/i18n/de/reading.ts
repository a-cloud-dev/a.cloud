import type { enReading } from '../en/reading'

export const deReading: Record<keyof typeof enReading, string> = {
  'reading.title': 'Darf {name} deine Dateien lesen?',
  'reading.body': '{name} kann dann alle deine {kinds} lesen, auch neue. Ändern oder löschen kann sie sie nicht. Zurücknehmen kannst du das in deinem Konto unter Dateien in Apps.',
  'reading.why': 'Die App schreibt: {why}',
  'reading.withShared': 'Auch Dateien, die andere mit dir geteilt haben, und Teamordner',
  'reading.leavesAgents': 'Deine Agenten können diese App dann nicht mehr nutzen. Du kannst sie in deinen Schlüsseln wieder erlauben.',
  'reading.notNow': 'Jetzt nicht',
  'reading.refuse': 'Nicht erlauben',
  'reading.allow': 'Erlauben',
  'reading.kind.pdf': 'als PDF benannten Dateien',
  'reading.kind.image': 'Bilder',
  'reading.kind.video': 'Videos',
  'reading.kind.audio': 'Audiodateien',
  'reading.kind.type': 'Dateien vom Typ {type}',
}
