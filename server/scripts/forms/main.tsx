import { useEffect, useState, type FormEvent } from 'react'
import { createRoot } from 'react-dom/client'
import { Button } from '../../resources/js/ui/Button'
import { TextField, TextareaField } from '../../resources/js/ui/Fields'
import './style.css'

function Form() {
  const [name, setName] = useState('')
  const [note, setNote] = useState('')

  useEffect(() => {
    const receive = (event: MessageEvent) => {
      if (event.source !== window.parent || !event.data || typeof event.data !== 'object') return
      const msg = event.data
      if (msg.type === 'acloud:theme' && msg.tokens) {
        for (const [key, value] of Object.entries(msg.tokens)) {
          if (typeof value === 'string') {
            document.documentElement.style.setProperty(key, value)
            if (key.startsWith('--color-')) {
              const name = key.slice(8)
              document.documentElement.style.setProperty('--' + (name === 'subtle' ? 'subtle-foreground' : name), value)
            }
          }
        }
      }
      if (msg.type === 'acloud:rpc:result' && msg.id === 'submit-1') {
        window.parent.postMessage({ type: 'acloud:toast', message: msg.ok ? 'Submitted' : 'Submission failed' }, '*')
      }
    }
    window.addEventListener('message', receive)
    window.parent.postMessage({ type: 'acloud:ready' }, '*')
    return () => window.removeEventListener('message', receive)
  }, [])

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    window.parent.postMessage({
      type: 'acloud:rpc',
      id: 'submit-1',
      action: 'submit',
      payload: { name, note },
    }, '*')
  }

  return (
    <form onSubmit={submit} className="flex flex-col items-start gap-3 p-4">
      <TextField label="Name" name="name" required value={name} onChange={(event) => setName(event.target.value)} />
      <TextareaField label="Feedback" name="note" rows={3} required value={note} onChange={(event) => setNote(event.target.value)} />
      <Button type="submit" variant="filled">Submit</Button>
    </form>
  )
}

createRoot(document.getElementById('root')!).render(<Form />)
