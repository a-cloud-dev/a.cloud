import { useState } from 'react'
import { useT } from '@/i18n'
import { RichText, richTextLabels, type DocNode, type RichTextImage } from '@/ui/RichText'

const PEOPLE = [
  { id: 1, name: 'Ada Lovelace' },
  { id: 2, name: 'Alan Turing' },
  { id: 3, name: 'Grace Hopper' },
]

const START: DocNode = {
  type: 'doc',
  content: [
    { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Launch plan' }] },
    { type: 'paragraph', content: [{ type: 'text', text: 'Bold', marks: [{ type: 'bold' }] }, { type: 'text', text: ' ideas first.' }] },
  ],
}

const BROKEN: DocNode = { type: 'doc', content: [{ type: 'script' }] }

export function RichTextDemo() {
  const t = useT()
  const labels = richTextLabels((key) => t(`rt.${key}`))
  const [value, setValue] = useState<DocNode | null>(START)
  const [data, setData] = useState<{ images: RichTextImage[]; query: string }>({ images: [], query: '' })
  const upload = async (file: File) => {
    const image = { src: `upload/${data.images.length + 1}`, url: URL.createObjectURL(file) }
    setData((current) => ({ ...current, images: [...current.images, image] }))
    return { src: image.src, name: file.name }
  }
  return (
    <div className="grid gap-3">
      <RichText
        value={value}
        onChange={setValue}
        mentions={PEOPLE.filter((person) => person.name.toLowerCase().includes(data.query.toLowerCase()))}
        onSearchMentions={(query) => setData((current) => ({ ...current, query }))}
        images={data.images}
        onUpload={upload}
        labels={labels}
      />
      <section aria-label="Reading">
        <RichText readOnly value={value} images={data.images} labels={labels} />
      </section>
      <section aria-label="Broken">
        <RichText readOnly value={BROKEN} labels={labels} />
      </section>
    </div>
  )
}
