import { describe, expect, it } from 'vitest'
import { coverCrop, defaultsForType, formChanged, formFromWork, inputFromForm, sharedLink } from '../../app/utils/work-form'
import { perFileProgress } from '../../app/utils/upload'
import { publishChecks, reorderKey } from '../../app/utils/reorder'

describe('work form', () => {
  it('builds the API input', () => {
    const f = { ...formFromWork(), title: '  Obra  ', altTitles: 'Um\n\n Dois ', releaseYear: '2024', originCountry: ' ' }
    expect(inputFromForm(f)).toMatchObject({ title: 'Obra', slug: undefined, altTitles: ['Um', 'Dois'], releaseYear: 2024, originCountry: null })
  })

  it('tracks real changes only', () => {
    const a = formFromWork()
    expect(formChanged(a, { ...a, title: '  ' })).toBe(false)
    expect(formChanged(a, { ...a, genreIds: ['g1'] })).toBe(true)
  })

  it('suggests defaults per type', () => {
    expect(defaultsForType('MANHWA', 'ja')).toEqual({ readingDirection: 'VERTICAL', originalLanguage: 'ko' })
    expect(defaultsForType('COMIC', 'en')).toEqual({ readingDirection: 'LTR', originalLanguage: 'en' })
  })

  it('warns when a cover is far from 2:3', () => {
    expect(coverCrop(800, 1200)).toBe('ok')
    expect(coverCrop(1200, 800)).toBe('wide')
    expect(coverCrop(400, 1200)).toBe('tall')
  })

  it('splits request progress per file', () => {
    expect(perFileProgress([10, 20, 5], 0)).toEqual([0, 0, 0])
    expect(perFileProgress([10, 20, 5], 15)).toEqual([10, 5, 0])
    expect(perFileProgress([10, 20, 5], 99)).toEqual([10, 20, 5])
  })
})

describe('keyboard reordering and publish checks', () => {
  it('maps keys to steps', () => {
    expect(reorderKey(' ', 2, 5, false)).toEqual({ kind: 'grab' })
    expect(reorderKey('Enter', 2, 5, true)).toEqual({ kind: 'drop' })
    expect(reorderKey('ArrowLeft', 2, 5, true)).toEqual({ kind: 'move', to: 1 })
    expect(reorderKey('ArrowRight', 2, 5, false)).toEqual({ kind: 'focus', to: 3 })
    expect(reorderKey('End', 2, 5, true)).toEqual({ kind: 'move', to: 4 })
    expect(reorderKey('ArrowLeft', 0, 5, true)).toEqual({ kind: 'none' })
    expect(reorderKey('Escape', 1, 5, true)).toEqual({ kind: 'cancel' })
    expect(reorderKey('Escape', 1, 5, false)).toEqual({ kind: 'none' })
    expect(reorderKey('a', 1, 5, true)).toEqual({ kind: 'none' })
  })

  it('blocks publishing until the chapter is ready', () => {
    const ready = { pages: 3, orderSaved: true, uploading: false, fieldsSaved: true, workPublished: false }
    const checks = publishChecks(ready)
    expect(checks.filter(c => c.blocking && !c.ok)).toEqual([])
    expect(checks.at(-1)).toMatchObject({ ok: false, blocking: false })
    expect(publishChecks({ ...ready, pages: 0 }).find(c => !c.ok)?.label).toBe('Envie as páginas do capítulo')
  })

  it('shows the link as the API makes it', () => {
    const f = { ...formFromWork(), title: 'Mar  Azul', synopsis: 'Um\nmar.' }
    expect(sharedLink(f)).toEqual({ title: 'Mar Azul', description: 'Um mar.', cover: true })
    expect(sharedLink({ ...f, synopsisUntranslated: true }).description).toBe('Leia Mar Azul no Mangytoons.')
    expect(sharedLink({ ...f, shareTitle: 'Leia Mar', shareDescription: 'Já!' })).toMatchObject({ title: 'Leia Mar', description: 'Já!' })
    expect(sharedLink({ ...f, shareTitle: 'Leia Mar', contentRating: 'MATURE' })).toEqual({ title: 'Mar Azul', description: 'Obra para maiores de 18 anos.', cover: false })
    const long = sharedLink({ ...f, synopsis: 'palavra, '.repeat(40) }).description
    expect(long.length).toBeLessThanOrEqual(200)
    expect(long.endsWith('palavra…')).toBe(true)
  })
})
