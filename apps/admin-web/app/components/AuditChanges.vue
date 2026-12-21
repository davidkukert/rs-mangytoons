<script setup lang="ts">
/**
 * Renders audit `changes`: `{ field: { before, after } }` diffs inline and
 * other values (snapshots, context) as text, collapsing large objects.
 */
const props = defineProps<{ changes: Record<string, unknown> }>()

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)
const short = (v: unknown) => (v === null || v === undefined ? '—' : typeof v === 'string' ? v : JSON.stringify(v))

interface Entry {
  field: string
  kind: 'diff' | 'value' | 'snapshot'
  before?: string
  after?: string
  json?: string
}

const entries = computed<Entry[]>(() =>
  Object.entries(props.changes ?? {}).map(([field, v]): Entry => {
    if (isObject(v) && ('before' in v || 'after' in v) && Object.keys(v).every(k => k === 'before' || k === 'after')) {
      return { field, kind: 'diff', before: short(v.before), after: short(v.after) }
    }
    if (isObject(v) || (Array.isArray(v) && JSON.stringify(v).length > 80)) {
      return { field, kind: 'snapshot', json: JSON.stringify(v, null, 2) }
    }
    return { field, kind: 'value', after: short(v) }
  }),
)
</script>

<template>
  <dl
    v-if="entries.length"
    class="changes"
  >
    <template
      v-for="e in entries"
      :key="e.field"
    >
      <dt>{{ e.field }}</dt>
      <dd v-if="e.kind === 'diff'">
        <del>{{ e.before }}</del> → <ins>{{ e.after }}</ins>
      </dd>
      <dd v-else-if="e.kind === 'snapshot'">
        <details>
          <summary>ver dados</summary>
          <pre>{{ e.json }}</pre>
        </details>
      </dd>
      <dd v-else>
        {{ e.after }}
      </dd>
    </template>
  </dl>
  <span
    v-else
    class="muted"
  >—</span>
</template>

<style scoped>
.changes {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 0.1rem 0.75rem;
  margin: 0;
  font-size: 0.85rem;
}

dt {
  font-weight: 600;
}

dd {
  margin: 0;
  overflow-wrap: anywhere;
  min-width: 0;
}

del {
  color: var(--danger);
}

ins {
  color: var(--ok);
  text-decoration: none;
}

pre {
  max-height: 16rem;
  overflow: auto;
  background: var(--surface-2);
  padding: 0.5rem;
  border-radius: var(--radius-sm);
  font-size: 0.8rem;
  white-space: pre-wrap;
}
</style>
