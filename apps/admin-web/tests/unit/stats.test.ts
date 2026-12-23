import { describe, expect, it } from 'vitest'
import { toCsv } from '../../app/utils/csv'
import { chaptersCsv, chartPoints, daysCsv, YEAR, type StatsDay } from '../../app/utils/stats'

const day = (i: number, extra: Partial<StatsDay> = {}): StatsDay => ({
  day: new Date(Date.UTC(2027, 0, 1 + i)).toISOString().slice(0, 10),
  reads: 2, finishes: 1, visitorReads: 1, newAccounts: null, subscriptions: null, ...extra,
})

describe('statistics', () => {
  it('has a column a day, and a week in a year', () => {
    expect(chartPoints([day(0), day(1)])).toEqual([{ day: '2027-01-01', value: 2 }, { day: '2027-01-02', value: 2 }])
    const year = chartPoints(Array.from({ length: YEAR }, (_, i) => day(i)))
    expect(year).toHaveLength(52)
    expect(year[1]).toEqual({ day: '2027-01-08', value: 14 })
  })
  it('leaves out of the file what the person cannot see', () => {
    expect(daysCsv([day(0)])).toBe('\uFEFFDia;Leituras;Terminadas;Leituras sem conta\r\n2027-01-01;2;1;1\r\n')
    const all = daysCsv([day(0, { newAccounts: 4, subscriptions: { sold: 3, ended: 2, refunded: 1 } })])
    expect(all.split('\r\n')[1]).toBe('2027-01-01;2;1;1;4;3;2;1')
  })
  it('keeps titles in their cells, and never as formulas', () => {
    expect(toCsv(['A'], [['x; "y"'], ['=1+1'], [-2]])).toBe('\uFEFFA\r\n"x; ""y"""\r\n\'=1+1\r\n-2\r\n')
    const c = { id: '1', workId: '2', workTitle: 'Sol', displayNumber: '1.5', title: '', reads: 3, finishes: 2 }
    expect(chaptersCsv([{ ...c, stopped: 1 }]).split('\r\n')[1]).toBe('Sol;1.5;;3;2;1')
    expect(chaptersCsv([{ ...c, stopped: null }]).split('\r\n')[1]).toBe('Sol;1.5;;3;2')
  })
})
