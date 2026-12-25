import { expect, test } from 'vitest'
import { appSearchHref, isLonger, resultsHref, sinceSeconds, suggestions, withPerson, wantsEverywhere, withoutOperators, withoutPerson } from './route'

test('a person is added to the query once and can be taken out again', () => {
  const added = withPerson('budget', 'Anna Weber')
  expect(added).toBe('budget von:"Anna Weber"')
  expect(withPerson(added, 'Anna Weber')).toBe(added)
  expect(withoutPerson(added, 'Anna Weber')).toBe('budget')
})

test('date buckets count back from now and unknown labels have no bound', () => {
  expect(sinceSeconds('week', 7 * 86_400_000)).toBe(0)
  expect(sinceSeconds('later', 1)).toBeNull()
})

test('the results link keeps only what narrows the search', () => {
  expect(resultsHref('a', { kinds: ['file'], from: 5 })).toBe('/search/results?q=a&kinds=file&from=5')
  expect(resultsHref('a')).toBe('/search/results?q=a')
  expect(resultsHref('a', { longer: false })).toBe('/search/results?q=a')
  expect(isLonger(resultsHref('a', { longer: true }))).toBe(true)
  expect(isLonger(resultsHref('a'))).toBe(false)
})

test('operators and date words are taken out of a query for the suggestion', () => {
  expect(withoutOperators('budget von:"Anna Weber" typ:ticket letzte Woche')).toBe('budget')
  expect(withoutOperators('plain words only')).toBe('plain words only')
  expect(withoutOperators('typ:ticket')).toBe('')
})

test('an empty result suggests widening the search first and plain hints always', () => {
  const narrowed = suggestions('budget von:anna', ['person'], null)
  expect(narrowed.map((entry) => entry.id)).toEqual(['allTypes', 'withoutOperators', 'spelling', 'fewer', 'operators'])
  expect(narrowed[0]?.href).toContain('q=budget')
  expect(narrowed[0]?.href).not.toContain('kinds=')
  expect(narrowed[1]?.href).toContain('kinds=person')
  expect(suggestions('budget', [], null).map((entry) => entry.id)).toEqual(['spelling', 'fewer', 'operators'])
})

test('an app search box deep-links into the platform search with its type preset', () => {
  expect(appSearchHref(' budget ', 'file')).toBe('/search/results?q=budget&kinds=file')
  expect(wantsEverywhere({ key: 'Enter', shiftKey: true })).toBe(true)
  expect(wantsEverywhere({ key: 'Enter', shiftKey: false })).toBe(false)
  expect(wantsEverywhere({ key: 'a', shiftKey: true })).toBe(false)
})
