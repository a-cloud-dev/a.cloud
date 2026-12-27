import { AppMark } from '@/ui/AppMark'
import accountMark from './marks/account.svg'
import adminMark from './marks/admin.svg'
import filesMark from './marks/files.svg'
import homeMark from './marks/home.svg'
import searchMark from './marks/search.svg'
import storeMark from './marks/store.svg'

export const CORE_MARKS = { home: homeMark, files: filesMark, admin: adminMark, account: accountMark, search: searchMark, store: storeMark } as const

export type AppId = keyof typeof CORE_MARKS

export function markUrl(): string {
  return '/favicon.svg?v=3'
}

export function AppIcon({ app, size = 28 }: { app: AppId; size?: number }) {
  return <AppMark src={CORE_MARKS[app]} size={size} />
}
