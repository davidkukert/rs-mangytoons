/** Row density of the panel's tables, shared by all of them and kept per browser. */
const KEY = 'mt.admin.density'

export function useTableDensity() {
  const density = useState<UiDensity>('admin-density', () => (localStorage.getItem(KEY) === 'compact' ? 'compact' : 'comfortable'))
  return computed<UiDensity>({
    get: () => density.value,
    set: (v) => {
      density.value = v
      if (v === 'compact') localStorage.setItem(KEY, v)
      else localStorage.removeItem(KEY)
    },
  })
}
