import { describe, expect, it } from 'vitest'
import { applyDifferences, differences, fileFromBase64, formFromSource, missingNames, SOURCE_INFO, sourceProblem, type SourceWork } from '../../app/utils/sources'
import { formFromWork, inputFromForm } from '../../app/utils/work-form'

const work: SourceWork = {
  externalId: '1', url: 'https://anilist.co/manga/1', title: 'Sea', altTitles: ['Umi', '海'], synopsis: 'A sea.', type: 'MANHWA',
  status: null, originalLanguage: 'ko', originCountry: 'KR', releaseYear: null, contentRating: 'MATURE', readingDirection: 'VERTICAL',
  genres: [{ name: 'Drama', id: 'g1' }, { name: 'Terror', id: null }], categories: [], tags: [{ name: 'Mar', id: 't1' }, { name: 'Oceano', id: 't1' }],
  authors: [{ name: 'Ana', id: null }], artists: [{ name: 'Ana', id: null }], hasCover: false, lookalikes: [],
}

describe('data from a public source', () => {
  it('fills in the form and keeps what the source does not say', () => {
    const base = formFromWork()
    const form = { ...base, ...formFromSource(work, base) }
    expect(form).toMatchObject({ altTitles: 'Umi\n海', status: 'ONGOING', releaseYear: '', genreIds: ['g1'], tagIds: ['t1'], authorIds: [] })
    expect(inputFromForm(form)).toMatchObject({ synopsisUntranslated: true, contentRating: 'MATURE', originCountry: 'KR' })
    expect(formFromSource({ ...work, synopsis: '' }, base).synopsisUntranslated).toBe(false)
  })

  it('compares with an existing work and only changes what was chosen', () => {
    const form = { ...formFromWork(), title: 'Mar', altTitles: 'umi', synopsis: 'Um mar.', type: 'MANHWA', originalLanguage: 'ko', releaseYear: '2020', genreIds: ['g9'], tagIds: ['t1'] }
    const d = differences(work, form)
    expect(d.map(x => x.key)).toEqual(['title', 'altTitles', 'synopsis', 'readingDirection', 'contentRating', 'originCountry', 'genres'])
    expect(d.find(x => x.key === 'altTitles')).toMatchObject({ next: 'Sea, 海', adds: true })
    expect(d.find(x => x.key === 'contentRating')).toMatchObject({ current: 'Livre', next: 'Adulto' })
    expect(applyDifferences(work, form, [])).toEqual({})
    expect(applyDifferences(work, form, ['altTitles', 'genres'])).toEqual({ altTitles: 'umi\nSea\n海', genreIds: ['g9', 'g1'] })
    expect(applyDifferences(work, form, ['synopsis'])).toEqual({ synopsis: 'A sea.', synopsisUntranslated: true })
    expect(applyDifferences(work, form, ['type'])).toEqual({ type: 'MANHWA' })
    const full = { ...form, altTitles: Array.from({ length: 20 }, (_, i) => `t${i}`).join('\n') }
    expect(differences(work, full).some(x => x.key === 'altTitles')).toBe(false)
  })

  it('lists what does not exist here', () => {
    expect(missingNames(work)).toEqual([
      { key: 'genres', label: 'Gêneros', names: ['Terror'] },
      { key: 'authors', label: 'Autoria', names: ['Ana'] },
      { key: 'artists', label: 'Arte', names: ['Ana'] },
    ])
  })

  it('makes a file out of the cover', async () => {
    const f = fileFromBase64(btoa('abc'), 'image/jpeg')
    expect([f.name, f.type, f.size]).toEqual(['capa.jpg', 'image/jpeg', 3])
  })

  it('explains every problem', () => {
    for (const p of ['UNAVAILABLE', 'BUSY', 'NOT_FOUND', 'REFUSED', 'TURNED_OFF'] as const) expect(sourceProblem(p, 'ANILIST').length).toBeGreaterThan(20)
    expect(Object.values(SOURCE_INFO).every(i => i.site.startsWith('https://') && i.rules.length)).toBe(true)
  })
})
