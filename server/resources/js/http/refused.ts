type Named = { installedApps?: readonly { id: string; name: string }[]; product: string }

export function nameAt(address: string, { installedApps, product }: Named): string {
  const [, area, id] = address.split(/[/?#]/)
  const app = area === 'apps' ? installedApps?.find((one) => one.id === id) : undefined
  return app?.name ?? product
}
