import { describe, expect, test } from 'vitest'
import { dataImageAllowed, filterStyle, msoList } from './styleFilter'

describe('filterStyle', () => {
  test('keeps harmless typography and drops everything else', () => {
    expect(filterStyle('color:#ff0000; font-weight:700; position:fixed; mso-line-height-rule:exactly')).toBe('color:#ff0000;font-weight:700')
  })

  test('drops values that could load or run something', () => {
    expect(filterStyle('background:url(http://evil/x.png)')).toBe('')
    expect(filterStyle('color:expression(alert(1))')).toBe('')
    expect(filterStyle('background-color:javascript:alert(1)')).toBe('')
  })

  test('keeps colour functions and font stacks', () => {
    expect(filterStyle("color:rgb(10, 20, 30);font-family:'Times New Roman', serif")).toBe("color:rgb(10, 20, 30);font-family:'Times New Roman', serif")
  })
})

describe('msoList', () => {
  test('reads the level of a Word list paragraph', () => {
    expect(msoList('margin-left:36pt;mso-list:l0 level2 lfo1')).toEqual({ level: 2 })
    expect(msoList('mso-list:Ignore')).toBeNull()
  })
})

describe('dataImageAllowed', () => {
  test('allows small raster data images only', () => {
    expect(dataImageAllowed('data:image/png;base64,AAAA', 100)).toBe(true)
    expect(dataImageAllowed('data:image/svg+xml;base64,AAAA', 100)).toBe(false)
    expect(dataImageAllowed('https://x/y.png', 100)).toBe(false)
    expect(dataImageAllowed(`data:image/png;base64,${'A'.repeat(400)}`, 100)).toBe(false)
  })
})
