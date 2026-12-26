export function onceLoaded<Page>(load: (name: string) => Promise<Page>): (name: string) => Page | Promise<Page> {
  const loaded = new Map<string, Page>()
  return (name) =>
    loaded.get(name) ??
    load(name).then((page) => {
      loaded.set(name, page)
      return page
    })
}
