import { MultiSelectField, Page, Properties, Property, Text, useState } from '@a-cloud/ui'

const FIRST = ['Berths', 'Pilots', 'Harbour dues'].map((label) => ({ value: label.toLowerCase(), label }))

const MANY = Array.from({ length: 30 }, (_, at) => ({ value: `quay ${at + 1}`, label: `Quay ${at + 1}` }))

export function Labels({ many }: { many: boolean }) {
  const [options, setOptions] = useState(many ? MANY : FIRST)
  const [values, setValues] = useState(['pilots'])
  const create = (name: string) => {
    setOptions((before) => [...before, { value: name.toLowerCase(), label: name }])
    setValues((before) => [...before, name.toLowerCase()])
  }
  return (
    <Page title="Labels" width="readable">
      <MultiSelectField label="Labels" values={values} options={options} onChange={setValues} onCreate={create} />
      <Properties>
        <Property label="Also">
          <MultiSelectField label="Also" values={[]} options={FIRST} onChange={setValues} />
        </Property>
      </Properties>
      <Text>{`Chosen: ${values.join(', ')}`}</Text>
    </Page>
  )
}
