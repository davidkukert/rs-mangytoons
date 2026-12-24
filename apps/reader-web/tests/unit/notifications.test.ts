import { describe, expect, it } from 'vitest'
import { groupNotifications, type NotificationItem } from '../../app/utils/notifications'

const NOW = new Date(2026, 11, 21, 15, 0)

function item(id: string, work: string, number: number, day: number, hour: number, read = false): NotificationItem {
  const at = new Date(2026, 11, day, hour).toISOString()
  return {
    id,
    kind: 'NEW_CHAPTER',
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
    expect(days.map(d => [d.label, d.groups.map(g => [g.title, g.text])])).toEqual([
      ['Hoje', [['a', '3 capítulos novos: 4 a 6'], ['b', 'Capítulo 1']]],
      ['Ontem', [['a', '2 capítulos novos: 2 e 3']]],
    ])
  })

  it('joins the answers to one comment', () => {
    const answer = (id: string, commentId: string, hour: number, read = false): NotificationItem => ({ ...item(id, 'a', 2, 21, hour, read), kind: 'COMMENT_REPLY', commentId, actor: 'Ana' })
    const [day] = groupNotifications([answer('3', 'x', 14), answer('2', 'y', 13), answer('1', 'x', 12, true)], NOW)
    expect(day!.groups.map(g => [g.text, g.to, g.unreadIds])).toEqual([
      ['2 respostas ao seu comentário · Capítulo 2', '/ler/c3?comentario=x', ['3']],
      ['Ana respondeu ao seu comentário · Capítulo 2', '/ler/c2?comentario=y', ['2']],
    ])
  })

  it('leads to the list where the answer is', () => {
    const [day] = groupNotifications([{ ...item('1', 'a', 1, 21, 10), work: null, chapter: null, kind: 'COMMENT_REPLY', actor: 'Ana', commentId: 'x', list: { id: 'l', title: 'Terror curto' } }], NOW)
    expect(day!.groups[0]).toMatchObject({ title: 'Terror curto', text: 'Ana respondeu ao seu comentário na lista', to: '/listas/l?comentario=x' })
  })

  it('tells about lists of people followed and the own profile', () => {
    const plain = { createdAt: item('1', 'a', 1, 21, 10).createdAt, readAt: null, chapter: null, work: null }
    const [day] = groupNotifications([
      { ...plain, id: '1', kind: 'NEW_LIST', actor: 'Ana', list: { id: 'l', title: 'Terror curto' } },
      { ...plain, id: '2', kind: 'PROFILE_HIDDEN' },
      // the list is not open any more
      { ...plain, id: '3', kind: 'NEW_LIST', actor: 'Ana', list: null },
    ], NOW)
    expect(day!.groups.map(g => [g.title, g.text, g.to])).toEqual([
      ['Terror curto', 'Ana publicou esta lista', '/listas/l'],
      ['Seu perfil público', 'Ocultado pela moderação: só você vê sua página.', '/perfil#h-publico'],
    ])
  })

  it('opens the first unread chapter in reading order', () => {
    const [day] = groupNotifications([item('1', 'a', 6, 21, 14), item('2', 'a', 5, 21, 13), item('3', 'a', 4, 21, 12, true)], NOW)
    expect(day!.groups[0]).toMatchObject({ to: '/ler/c2', unreadIds: ['2', '1'] })
    const [read] = groupNotifications([item('1', 'a', 6, 21, 14, true), item('2', 'a', 5, 21, 13, true)], NOW)
    expect(read!.groups[0]).toMatchObject({ to: '/ler/c2', unreadIds: [] })
  })

  it('keeps resolved reports apart from new chapters', () => {
    const resolved = (i: NotificationItem): NotificationItem => ({ ...i, kind: 'REPORT_RESOLVED' })
    const [day] = groupNotifications([resolved(item('9', 'a', 2, 21, 14)), item('8', 'a', 7, 21, 13), resolved(item('7', 'a', 1, 21, 12, true)), item('6', 'a', 6, 21, 11)], NOW)
    expect(day!.groups.map(g => [g.text, g.to, g.unreadIds])).toEqual([
      ['Corrigido: Capítulo 2', '/ler/c9', ['9']],
      ['2 capítulos novos: 6 e 7', '/ler/c6', ['6', '8']],
      ['Corrigido: Capítulo 1', '/ler/c7', []],
    ])
  })

  it('shows decisions about lists one by one', () => {
    const about = (id: string, hour: number, kind: NotificationItem['kind']): NotificationItem => ({ ...item(id, 'a', 1, 21, hour), kind, chapter: null, work: null, list: { id: 'l1', title: 'Férias' } })
    const [day] = groupNotifications([about('2', 14, 'LIST_HIDDEN'), about('1', 13, 'LIST_APPROVED'), { ...about('0', 12, 'LIST_APPROVED'), list: null }], NOW)
    expect(day!.groups.map(g => [g.title, g.to, g.unreadIds])).toEqual([['Férias', '/listas/l1', ['2']], ['Férias', '/listas/l1', ['1']]])
  })

  it('says what happened in a translation group', () => {
    const about = (id: string, hour: number, kind: NotificationItem['kind'], more: Partial<NotificationItem>): NotificationItem => ({ ...item(id, 'a', 1, 21, hour), kind, chapter: null, work: null, ...more })
    const [day] = groupNotifications([
      about('3', 14, 'GROUP_RETURNED', { group: { name: 'Lua' }, subject: 'Obra · Capítulo 5', note: 'Falta a página 2.' }),
      about('2', 13, 'GROUP_REFUSED', { subject: 'Meu grupo', note: 'Nome repetido.' }),
      about('1', 12, 'GROUP_INVITE', { group: null }),
    ], NOW)
    expect(day!.groups.map(g => [g.title, g.text, g.to])).toEqual([
      ['Lua', 'Capítulo devolvido para ajustes: Obra · Capítulo 5: Falta a página 2.', '/perfil#h-grupos'],
      ['Meu grupo', 'Seu pedido de grupo não foi aceito: Nome repetido.', '/grupos/pedir'],
    ])
  })

  it('skips notices whose chapter or work is gone', () => {
    expect(groupNotifications([{ ...item('1', 'a', 1, 21, 10), chapter: null }, { ...item('2', 'a', 2, 21, 9), work: null }], NOW)).toEqual([])
  })
})
