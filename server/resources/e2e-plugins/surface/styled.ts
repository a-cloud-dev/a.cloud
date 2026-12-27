export const styled = (address: string) =>
  new Promise((done) => {
    const link = document.createElement('link')
    link.rel = 'stylesheet'
    link.href = address
    link.onload = done
    document.head.append(link)
  })
