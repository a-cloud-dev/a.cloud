import { describe, expect, test } from 'vitest'
import { formatNumberText, isStep, parseNumberText } from './numberText'

describe('number text', () => {
  test('takes comma or point by the language', () => {
    expect(['2,5', '2.5', '1.500', '1.500,25', '0.125', '-3', '−3'].map((text) => parseNumberText(text, 'de'))).toEqual([2.5, 2.5, 1500, 1500.25, 0.125, -3, -3])
    expect(['2.5', '2,5', '1,500', '1,500.25', '0,125', '.5'].map((text) => parseNumberText(text, 'en'))).toEqual([2.5, 2.5, 1500, 1500.25, 0.125, 0.5])
    expect([formatNumberText(1234.5, 'de'), formatNumberText(1234.5, 'en')]).toEqual(['1234,5', '1234.5'])
  })

  test('turns lengths into the unit of the field', () => {
    expect(['1 in', '2,5cm', '72 pt', '10 mm', '10', '1"'].map((text) => parseNumberText(text, 'de', 'mm'))).toEqual([25.4, 25, 25.4, 10, 10, 25.4])
    expect(['1 in', '25.4 MM', '2.54 cm'].map((text) => parseNumberText(text, 'en', 'pt'))).toEqual([72, 72, 72])
  })

  test('refuses what is no number or another unit', () => {
    expect(['', 'wide', '1,2,3', '5 kg', '3 pt 4', '1e5'].map((text) => parseNumberText(text, 'en', 'mm'))).toEqual([null, null, null, null, null, null])
    expect([parseNumberText('5 %', 'en', '%'), parseNumberText('5 cm', 'en', '%'), parseNumberText('5 cm', 'en')]).toEqual([5, null, null])
  })

  test('knows what lies on a step', () => {
    expect([isStep(0.3, 0.1, 0), isStep(1.05, 0.1, 0), isStep(5, 2, 1), isStep(4, 2, 1), isStep(2.5, 1, 0)]).toEqual([true, false, true, false, false])
  })
})
