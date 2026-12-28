export default (surface) => {
  const list = document.createElement('div')
  const more = document.createElement('button')
  const line = (text) => {
    const made = document.createElement('p')
    made.style.cssText = 'margin: 0; line-height: 30px'
    made.textContent = text
    list.append(made)
  }
  const draw = ({ lines }) => {
    list.replaceChildren()
    for (let at = 1; at <= lines; at += 1) line(`Berth ${at}`)
  }
  more.textContent = 'One more'
  more.style.cssText = 'display: block; height: 40px; margin: 10px 0'
  more.onclick = () => line('Another')
  document.body.append(list, more)
  draw(surface.data)
  surface.onData(draw)
}
