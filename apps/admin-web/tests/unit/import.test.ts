import { describe, expect, it } from 'vitest'
import { chapterIssues, chaptersFromArchive, orderAfterImport, parseChapterName, scheduleTimes, sortChapters, type ArchiveEntry, type ImportPage } from '../../app/utils/import'
import { ApiError } from '#web-core/graphql'
import { Pace } from '../../app/utils/upload'
import { importChapter, type ImportApi, type ImportProgress } from '../../app/utils/import-runner'

const entry = (path: string, size = 10): ArchiveEntry => ({ path, size, encrypted: false, read: async type => new Blob(['x'], { type }) })
const volumes = [{ id: 'v2', number: 2 }]

describe('chapter names', () => {
  it.each([
    ['Cap. 012.5', '12.5', null, ''],
    ['Capítulo 7 - O começo', '7', null, 'O começo'],
    ['Capi\u0301tulo 7', '7', null, ''],
    ['Vol. 2 Cap. 10', '10', 2, ''],
    ['Obra v02 c015 (2024) [Grupo 9]', '15', 2, ''],
    ['chapter_003_a_volta', '3', null, 'a volta'],
    ['001 - Dia 100', '1', null, 'Dia 100'],
    ['100 dias 12', '12', null, ''],
    ['Obra 2 - 015', '15', null, ''],
    ['Ep 4,5', '4.5', null, ''],
    ['12', '12', null, ''],
    ['Extras', '', null, ''],
    ['Vol 3', '', 3, ''],
  ])('%s', (name, number, volume, title) => {
    expect(parseChapterName(name)).toEqual({ number, volume, title })
  })
})

describe('archives', () => {
  it('makes one chapter of a CBZ, in natural order and without system files', () => {
    const [c, ...rest] = chaptersFromArchive('Obra 04.cbz', [
      entry('b/10.jpg'), entry('b/2.jpg'), entry('a/1.PNG'), entry('__MACOSX/a/._1.png'), entry('ComicInfo.xml'), entry('b/11.heic'),
    ], { volumes })
    expect(rest).toEqual([])
    expect(c!.number).toBe('4')
    expect(c!.pages.map(p => p.name)).toEqual(['1.PNG', '2.jpg', '10.jpg'])
    expect(c!.pages[0]!.type).toBe('image/png')
    expect(c!.ignored).toEqual(['b/11.heic'])
  })

  it('makes one chapter per folder of a ZIP and finds the volume above it', () => {
    const list = sortChapters(chaptersFromArchive('lote.zip', [
      entry('Volume 2/Cap 10/1.jpg'), entry('Volume 2/Cap 9/1.jpg'), entry('Volume 5/Cap 11/1.jpg'), entry('leia-me.txt'),
    ], { volumes }))
    expect(list.map(c => [c.number, c.volumeId, c.missingVolume, c.included])).toEqual([
      ['9', 'v2', null, true], ['10', 'v2', null, true], ['11', '', 5, true], ['', '', null, false],
    ])
  })

  it('points out what blocks a chapter', () => {
    const list = chaptersFromArchive('lote.zip', [entry('1/a.jpg'), entry('01/a.jpg'), entry('3/a.jpg', 30 * 1024 * 1024), entry('4/a.jpg')], { volumes })
    const issues = (i: number) => chapterIssues(list[i]!, list, new Set([4])).map(x => x.text)
    expect(issues(0)).toEqual(['Número repetido na lista'])
    list[1]!.included = false
    expect(issues(0)).toEqual([])
    expect(issues(2)[0]).toMatch('maior que 20 MB')
    expect(issues(3)).toEqual(['A obra já tem este capítulo'])
  })
})

describe('after the import', () => {
  it('keeps an ascending work ascending and leaves a custom order alone', () => {
    const ch = (id: string, number: number) => ({ id, number })
    expect(orderAfterImport([ch('a', 1), ch('c', 5), ch('b', 3)], new Set(['b']))).toEqual(['a', 'b', 'c'])
    expect(orderAfterImport([ch('a', 1), ch('b', 3)], new Set(['b']))).toBeNull()
    expect(orderAfterImport([ch('c', 5), ch('a', 1), ch('b', 3)], new Set(['b']))).toBeNull()
  })

  it('spaces publications by days at the same time', () => {
    expect(scheduleTimes(new Date(2027, 0, 30, 9), 3, 7).map(d => [d.getMonth(), d.getDate(), d.getHours()])).toEqual([[0, 30, 9], [1, 6, 9], [1, 13, 9]])
  })
})

describe('runner', () => {
  /** A server that can lose requests (`before`) or answers (`after`). */
  function server(faults: ('before' | 'after' | 'late' | null)[] = []) {
    const chapters: string[] = []
    const pages: string[] = []
    let late: (() => void) | null = null
    const drop = () => Object.assign(new Error('rede'), { kind: 'net' })
    const fault = () => faults.shift() ?? null
    const api: ImportApi = {
      create: async () => {
        const f = fault()
        if (f === 'before') throw drop()
        chapters.push('c1')
        if (f) throw drop()
        return 'c1'
      },
      findCreated: async () => chapters[0] ?? null,
      pageCount: async () => pages.length,
      send: async (_c, files, expected) => {
        const f = fault()
        if (f === 'before') throw drop()
        const commit = () => {
          if (pages.length !== expected) throw Object.assign(new Error('conflito'), { kind: 'conflict' })
          pages.push(...files.map(x => x.name))
        }
        if (f === 'late') {
          late = commit // reaches the server just before the repetition does
          throw drop()
        }
        late?.()
        late = null
        commit()
        if (f === 'after') throw drop()
      },
      isTransient: e => (e as { kind?: string }).kind === 'net',
      isConflict: e => (e as { kind?: string }).kind === 'conflict',
      wait: async () => {},
    }
    return { api, chapters, pages }
  }
  const pages: ImportPage[] = Array.from({ length: 50 }, (_, i) => ({ name: `${i + 1}.jpg`, size: 1, type: 'image/jpeg', read: async () => new Blob(['x']) }))
  const names = pages.map(p => p.name)
  const target = { number: 1, title: '', volumeId: null, language: 'pt-BR' }

  it.each([
    ['no failures', []],
    ['requests lost', ['before', 'before', null, 'before']],
    ['answers lost', ['after', 'after', 'after', 'after']],
    ['a request that arrives late', [null, null, 'late']],
  ] as const)('sends every page once and in order: %s', async (_n, faults) => {
    const s = server([...faults])
    const progress: ImportProgress = { chapterId: null, sent: 0 }
    await importChapter(s.api, target, pages, progress, () => {})
    expect(s.chapters).toEqual(['c1'])
    expect(s.pages).toEqual(names)
    expect(progress.sent).toBe(50)
  })

  it('sends fewer at a time when the API needs too long, and keeps that pace', async () => {
    const s = server([])
    const sizes: number[] = []
    const send = s.api.send
    s.api.send = async (c, files, expected, p) => {
      sizes.push(files.length)
      if (files.length > 3) throw new ApiError('slow', { code: 'UPLOAD_TOO_SLOW' })
      await send(c, files, expected, p)
    }
    const pace = new Pace()
    await importChapter(s.api, target, pages, { chapterId: null, sent: 0 }, () => {}, pace)
    expect(s.pages).toEqual(names)
    expect(sizes.slice(0, 4)).toEqual([10, 5, 2, 2])
    expect(pace.files).toBe(2)
    // one image can't be split
    s.api.send = async () => {
      throw new ApiError('slow', { code: 'UPLOAD_TOO_SLOW' })
    }
    s.pages.length = 0
    await expect(importChapter(s.api, target, pages, { chapterId: 'c1', sent: 0 }, () => {}, pace)).rejects.toThrow('slow')
    expect(pace.files).toBe(1)
  })

  it('gives up after a few attempts and continues later from where it stopped', async () => {
    const s = server([null, null, 'after', 'before', 'before', 'before', 'before'])
    const progress: ImportProgress = { chapterId: null, sent: 0 }
    await expect(importChapter(s.api, target, pages, progress, () => {})).rejects.toThrow('rede')
    expect(progress).toEqual({ chapterId: 'c1', sent: 20 })
    await importChapter(s.api, target, pages, progress, () => {})
    expect(s.pages).toEqual(names)
    expect(s.chapters).toEqual(['c1'])
  })
})
