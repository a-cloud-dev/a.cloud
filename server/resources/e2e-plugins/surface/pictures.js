export default async function pictures(surface) {
  const told = document.createElement('p')
  document.body.append(told)
  const say = async (name, size) => {
    const picture = await surface.preview(name, { size })
    if (picture === null) return `${name} none`
    const drawn = await createImageBitmap(picture)
    return `${name} ${drawn.width}x${drawn.height}`
  }
  const many = await Promise.all(Array.from({ length: 20 }, () => say('plan', 96)))
  told.textContent = [...new Set(many), await say('plan', 400), await say('notes', 96), await say('other', 96).catch(() => 'other refused')].join(', ')
}
