import { expect, test } from 'vitest'
import { translatorFor } from '@/i18n'
import type { AiTold } from '@/types/api'
import { noticeWords, toldWords } from './told'

const TOLD: readonly AiTold[] = [
  { kind: 'hits', count: 3, query: 'heron' },
  { kind: 'photos', count: 0 },
  { kind: 'drawn', title: 'Q4' },
  { kind: 'cancelled' },
]

test('what the assistant did is told in the language of the person', () => {
  const [de, en] = [translatorFor('de'), translatorFor('en')]
  expect(TOLD.map((told) => toldWords(de, told))).toEqual(['3 Treffer für „heron“', '0 Fotos gefunden', 'Visualisierung „Q4“ erstellt', 'Aktion abgebrochen.'])
  expect(TOLD.map((told) => toldWords(en, told))).toEqual(['3 hits for “heron”', '0 photos found', 'Drew “Q4”', 'Action cancelled.'])
  expect(noticeWords(de, 'steps_used_up')).toBe('Maximale Schrittzahl erreicht.')
  expect(noticeWords(en, 'steps_used_up')).toBe('The largest number of steps is reached.')
})
