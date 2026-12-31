import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, test } from 'vitest'
import { de as dePermissions } from '@/i18n/de/permissions'
import { en as enPermissions } from '@/i18n/en/permissions'
import { ACTION_SUMMARIES, ROLE_SUMMARIES } from './catalogueText'

const CATALOGUE = resolve(import.meta.dirname, '../../../../../../crates/people/src/rules/catalogue')
const read = (name: string) => readFileSync(resolve(CATALOGUE, name), 'utf8')
const constants = new Map([...read('mod.rs').matchAll(/pub const (\w+): &str = "([^"]+)"/g)].map((match) => [match[1], match[2]]))

function actionIds(): string[] {
  return [...read('actions.rs').matchAll(/ActionDef \{\s*id: ([^,]+),/g)].map((match) => {
    const raw = (match[1] ?? '').trim()
    return raw.startsWith('"') ? raw.slice(1, -1) : (constants.get(raw) ?? raw)
  })
}

function roleIds(): string[] {
  return [...read('roles.rs').matchAll(/RoleDef \{\s*ladder: Ladder::(\w+),\s*name: "(\w+)"/g)].map((match) => `${(match[1] ?? '').toLowerCase()}.${match[2]}`)
}

const en: Record<string, string> = enPermissions
const de: Record<string, string> = dePermissions

describe('the access catalogue is translated', () => {
  test('every action of the Rust catalogue has an English and a German summary', () => {
    const ids = actionIds()
    expect(ids.length).toBeGreaterThan(0)
    expect(ids).toHaveLength(read('actions.rs').split('ActionDef {').length - 1)
    for (const id of ids) {
      const key = ACTION_SUMMARIES[id]
      expect(key, `no key for action ${id}`).toBeDefined()
      expect(en[key ?? ''], `en ${id}`).toBeTruthy()
      expect(de[key ?? ''], `de ${id}`).toBeTruthy()
      expect(de[key ?? '']).not.toBe(en[key ?? ''])
    }
  })

  test('every role of the Rust catalogue has an English and a German summary', () => {
    const ids = roleIds()
    expect(ids.length).toBeGreaterThan(0)
    expect(ids).toHaveLength(read('roles.rs').split('RoleDef {').length - 1)
    for (const id of ids) {
      const key = ROLE_SUMMARIES[id]
      expect(key, `no key for role ${id}`).toBeDefined()
      expect(en[key ?? ''], `en ${id}`).toBeTruthy()
      expect(de[key ?? ''], `de ${id}`).toBeTruthy()
    }
  })
})
