/**
 * Breadcrumbs. The layout starts the trail with the page's section (from the
 * sidebar); detail pages add their own steps, e.g.
 * `useTrail(() => [{ label: work.title, to: `/obras/${id}` }, { label: 'Capítulo 3' }])`.
 * Steps are tied to the path that set them, so a page leaving never wipes the
 * trail of the page that replaced it.
 */
export interface TrailStep {
  label: string
  to?: string
}

export function useTrailState() {
  return useState<{ path: string, steps: TrailStep[] }>('admin-trail', () => ({ path: '', steps: [] }))
}

export function useTrail(steps: () => TrailStep[]) {
  const state = useTrailState()
  const path = useRoute().path
  watchEffect(() => {
    state.value = { path, steps: steps().filter(s => s.label) }
  })
}
