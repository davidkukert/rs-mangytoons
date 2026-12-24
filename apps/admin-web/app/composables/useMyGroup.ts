/** The group of the route, among the ones of the person. Pages under /meu-grupo/[id] only open with one. */
export function useMyGroup() {
  const id = String(useRoute().params.id)
  const found = useSession().groups.value.find(g => g.group.id === id)
  if (!found) throw createError({ statusCode: 404, statusMessage: 'Grupo não encontrado', fatal: true })
  return { ...found.group, leader: found.role === 'LEADER' }
}
