import { rootEntries, rootFolder } from './store.ts'

export type Session = { id: string; userId: number | null; signIn?: string | null; errors: Record<string, string> }
export type PageResult = { component: string; props: Record<string, unknown> } | { redirect: string } | { status: number; message: string }

const SECURITY = { hasPassword: true, twoFactorPolicy: 'optional', mustEnroll: false, totpEnabled: true, recoveryRemaining: 8, passkeys: [{ id: 1, name: 'Laptop', createdAt: 1_760_000_000, lastUsedAt: 1_765_000_000 }], notices: [], identities: [], linkable: [] }

export function resolvePage(session: Session, path: string): PageResult {
  if (path === '/about') return { component: 'About', props: { about: { version: 'dev', sourceUrl: 'https://example.org/', apps: [] } } }
  if (session.userId === null) return path === '/login' ? { component: 'auth/Login', props: { login: { sso: [], ssoOnly: false, error: null } } } : { redirect: '/login' }
  switch (path) {
    case '/':
    case '/login':
      return { redirect: '/files' }
    case '/files': {
      const folder = rootFolder()
      return { component: 'files/Folder', props: { folder, crumbs: [{ id: folder.id, name: folder.name }], entries: { data: rootEntries() } } }
    }
    case '/files/recent':
      return { component: 'files/Collection', props: { collection: 'recent', entries: rootEntries().filter((entry) => !entry.isDir) } }
    case '/account':
      return { component: 'account/Profile', props: {} }
    case '/account/security':
      return { component: 'account/Security', props: { security: SECURITY } }
    case '/account/apps':
      return { component: 'account/Apps', props: { tokens: [], apps: [], chosen: null } }
    default:
      return { status: 404, message: 'Not found' }
  }
}
