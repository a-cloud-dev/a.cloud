export const bundles = [
  { id: 'university', apps: ['tex', 'references', 'docs-editor', 'slides-editor', 'wiki', 'projects'] },
  { id: 'consulting', apps: ['projects', 'wiki', 'docs-editor', 'sheets-editor', 'slides-editor', 'pdf-editor', 'forms'] },
  { id: 'creative', apps: ['diagrams', 'slides-editor', 'pdf-editor', 'projects'] },
] as const

export function bundleApps<T extends { id: string; registryId: string | null; builtin: boolean }>(ids: readonly string[], catalog: T[]): T[] {
  return ids.flatMap((id) => {
    const item = catalog.find((entry) => entry.id === id && entry.registryId === 'official' && !entry.builtin)
    return item ? [item] : []
  })
}
