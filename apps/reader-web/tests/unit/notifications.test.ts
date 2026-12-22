import { describe, expect, it } from 'vitest'
import { groupNotifications, type NotificationItem } from '../../app/utils/notifications'

const NOW = new Date(2026, 11, 21, 15, 0)

function item(id: string, work: string, number: number, day: number, hour: number, read = false): NotificationItem {
  const at = new Date(2026, 11, day, hour).toISOString()
  return {
    id,
    createdAt: at,
    readAt: read ? at : null,
    chapter: { id: `c${id}`, number, displayNumber: String(number), title: '' },
    work: { id: work, slug: work, title: work, cover: null },
  }
}

describe('groupNotifications', () => {
  it('groups by day and work, even when works alternate', () => {
    const days = groupNotifications([
      item('6', 'a', 6, 21, 14),
      item('5', 'b', 1, 21, 13),
      item('4', 'a', 5, 21, 12),
      item('3', 'a', 4, 21, 11, true),
      item('2', 'a', 3, 20, 10),
      item('1', 'a', 2, 20, 9),
    ], NOW)
    expect(days.map(d => [d.label, d.groups.map(g => [g.work.id, g.text])])).toEqual([
      ['Hoje', [['a', '3 capítulos novos: 4 a 6'], ['b', 'Capítulo 1']]],
      ['Ontem', [['a', '2 capítulos novos: 2 e 3']]],
    ])
  })

  it('opens the first unread chapter in reading order', () => {
    const [day] = groupNotifications([item('1', 'a', 6, 21, 14), item('2', 'a', 5, 21, 13), item('3', 'a', 4, 21, 12, true)], NOW)
    expect(day!.groups[0]).toMatchObject({ target: 'c2', unreadIds: ['2', '1'] })
    const [read] = groupNotifications([item('1', 'a', 6, 21, 14, true), item('2', 'a', 5, 21, 13, true)], NOW)
    expect(read!.groups[0]).toMatchObject({ target: 'c2', unreadIds: [] })
  })

  it('skips notices whose chapter or work is gone', () => {
    expect(groupNotifications([{ ...item('1', 'a', 1, 21, 10), chapter: null }, { ...item('2', 'a', 2, 21, 9), work: null }], NOW)).toEqual([])
  })
})
