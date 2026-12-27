import { de as germanAdministration } from './de/administration'
import { de as germanBase } from './de/base'
import { de as germanTrouble } from './de/trouble'
import { en as englishAdministration } from './en/administration'
import { en as englishBase } from './en/base'
import { en as englishTrouble } from './en/trouble'

const de = { ...germanBase, ...germanAdministration, ...germanTrouble }
const en = { ...englishBase, ...englishAdministration, ...englishTrouble }

export { de, en }
export type MessageKey = keyof typeof en
export type PluralKey = {
  [K in MessageKey]: K extends `${infer Base}.other` ? (`${Base}.one` extends MessageKey ? Base : never) : never
}[MessageKey]
