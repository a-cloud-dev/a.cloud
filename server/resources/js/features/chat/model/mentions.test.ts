import { describe, expect, test } from 'vitest'
import { memberOf } from '../fixtures'
import { bodyParts, mentionedIds } from './mentions'

const members = [memberOf('Anna Weber', 'anna'), memberOf('Bob Stone', 'bob')]

describe('mentions', () => {
  test('the ids of mentioned members are collected once', () => {
    expect(mentionedIds('@Anna Weber and @anna, hi @Bob Stone', members)).toEqual(['@anna:example.test', '@bob:example.test'])
    expect(mentionedIds('no mention, mail@bob.test', members)).toEqual([])
  })

  test('a body is split into plain text, mentions and safe links', () => {
    const parts = bodyParts('Hi @Anna Weber see https://example.test/x. Done', ['Anna Weber', 'anna'])
    expect(parts.map((part) => [part.text, part.mention, part.href])).toEqual([
      ['Hi ', false, null],
      ['@Anna Weber', true, null],
      [' see ', false, null],
      ['https://example.test/x', false, 'https://example.test/x'],
      ['. Done', false, null],
    ])
  })
})
