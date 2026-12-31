import { de as germanAccount } from './de/account'
import { de as germanAdministration } from './de/administration'
import { de as germanBase } from './de/base'
import { de as germanManagers } from './de/managers'
import { de as germanStore } from './de/store'
import { de as germanTrouble } from './de/trouble'
import { en as englishAccount } from './en/account'
import { en as englishAdministration } from './en/administration'
import { en as englishBase } from './en/base'
import { en as englishManagers } from './en/managers'
import { en as englishStore } from './en/store'
import { en as englishTrouble } from './en/trouble'

const de = { ...germanBase, ...germanAccount, ...germanAdministration, ...germanManagers, ...germanStore, ...germanTrouble }
const en = { ...englishBase, ...englishAccount, ...englishAdministration, ...englishManagers, ...englishStore, ...englishTrouble }

export { de, en }
export type MessageKey = keyof typeof en
export type PluralKey = {
  [K in MessageKey]: K extends `${infer Base}.other` ? (`${Base}.one` extends MessageKey ? Base : never) : never
}[MessageKey]
