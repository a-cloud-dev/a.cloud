export default function first() {
  const button = document.createElement('button')
  const said = document.createElement('output')
  button.textContent = 'Ask for more'
  button.addEventListener('click', () => {
    import('./later.js').then(
      ({ edition }) => (said.textContent = `more of ${edition}`),
      () => (said.textContent = 'nothing came'),
    )
  })
  document.body.append(button, said)
}
