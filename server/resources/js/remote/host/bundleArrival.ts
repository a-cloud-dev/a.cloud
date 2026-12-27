const BUNDLE = /\/apps\/[^/]+\/bundle\//

export function onBundle(run: () => void): void {
  const watch = new PerformanceObserver((list) => {
    if (!list.getEntries().some(({ name }) => BUNDLE.test(name))) return
    watch.disconnect()
    run()
  })
  watch.observe({ type: 'resource', buffered: true })
}
