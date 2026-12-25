import { de as germanAdministration } from './de/administration'
import { de as germanBase } from './de/base'
import { en as englishAdministration } from './en/administration'
import { en as englishBase } from './en/base'

const de = { ...germanBase, ...germanAdministration }
const en = { ...englishBase, ...englishAdministration }

export { de, en }
export type MessageKey = keyof typeof en
export type PluralKey = {
  [K in MessageKey]: K extends `${infer Base}.other` ? (`${Base}.one` extends MessageKey ? Base : never) : never
}[MessageKey]
