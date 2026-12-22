export function activeHref(hrefs: readonly string[], path: string): string | undefined {
  return hrefs
    .filter((href) => {
      const route = href.split('?', 1)[0] ?? href
      return path === route || path.startsWith(`${route}/`)
    })
    .sort((first, second) => second.length - first.length)[0]
}
