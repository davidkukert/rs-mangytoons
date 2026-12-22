import { describe, expect, it } from 'vitest'
import { defaultSchedule, fromLocalInput, scheduleProblem, toLocalInput } from '../../app/utils/schedule'

describe('schedule', () => {
  it('round-trips the browser time and sends the matching instant', () => {
    const d = new Date(2027, 0, 5, 9, 30)
    expect(toLocalInput(d)).toBe('2027-01-05T09:30')
    expect(fromLocalInput('2027-01-05T09:30')?.getTime()).toBe(d.getTime())
  })

  it('rejects incomplete, invalid and past values', () => {
    const now = new Date(2027, 0, 5, 9, 30)
    expect(scheduleProblem('', now)).toMatch('Informe')
    expect(scheduleProblem('2027-01-05', now)).toMatch('Informe')
    expect(scheduleProblem('2027-13-05T10:00', now)).toMatch('Informe')
    expect(scheduleProblem('2027-01-05T09:30', now)).toMatch('futuro')
    expect(scheduleProblem('2027-01-05T09:31', now)).toBeNull()
  })

  it('suggests a full hour, at least one hour ahead', () => {
    expect(toLocalInput(defaultSchedule(new Date(2027, 0, 5, 9, 0)))).toBe('2027-01-05T10:00')
    expect(toLocalInput(defaultSchedule(new Date(2027, 0, 5, 22, 10)))).toBe('2027-01-06T00:00')
  })
})
