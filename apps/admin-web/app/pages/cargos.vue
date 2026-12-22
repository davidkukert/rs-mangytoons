<script setup lang="ts">
import { Plus } from 'lucide-vue-next'
import { CREATE_ROLE, DELETE_ROLE, ROLES, UPDATE_ROLE } from '~/graphql/operations'
import type { PermissionInfo, Role } from '~/graphql/types'
import { ApiError } from '#web-core/graphql'

useHead({ title: 'Cargos e permissões — Mangytoons Admin' })
const api = useApi()
const toast = useToast()
const { confirm } = useConfirm()
const list = useAsync(() => api.request<{ roles: Role[], permissions: PermissionInfo[] }>(ROLES))

const editing = ref<Role | 'new' | null>(null)
const form = reactive({ key: '', name: '', description: '', permissions: [] as string[] })
const error = ref<unknown>(null)
function edit(r: Role | 'new') {
  editing.value = r
  error.value = null
  form.key = r === 'new' ? '' : r.key
  form.name = r === 'new' ? '' : r.name
  form.description = r === 'new' ? '' : r.description
  form.permissions = r === 'new' ? [] : [...r.permissions]
}
const fieldError = (f: string) => (error.value instanceof ApiError ? error.value.fieldError(f) : undefined)
const generalError = computed(() => error.value && !(error.value instanceof ApiError && error.value.fields.length))

async function save() {
  const r = editing.value
  if (!r) return
  const input = { name: form.name.trim(), description: form.description.trim(), permissions: form.permissions }
  if (r !== 'new') {
    const removed = r.permissions.filter(p => !form.permissions.includes(p))
    if (removed.length && !await confirm({
      title: 'Remover permissões?',
      message: `Usuários com o cargo “${r.name}” perdem imediatamente:\n${removed.join(', ')}`,
      confirmLabel: 'Salvar',
      danger: true,
    })) return
  }
  error.value = null
  try {
    if (r === 'new') await api.request(CREATE_ROLE, { key: form.key.trim(), i: input })
    else await api.request(UPDATE_ROLE, { id: r.id, i: input })
    toast.ok('Cargo salvo.')
    editing.value = null
    await list.refresh()
  }
  catch (e) {
    error.value = e
  }
}
const editorOpen = computed({
  get: () => editing.value !== null,
  set: (v: boolean) => {
    if (!v) editing.value = null
  },
})
const COLUMNS: UiColumn[] = [
  { key: 'name', label: 'Cargo' },
  { key: 'permissions', label: 'Permissões', block: true },
  { key: 'actions', label: 'Ações', hideLabel: true, align: 'end' },
]
async function remove(r: Role) {
  if (!await confirm({ title: `Excluir o cargo “${r.name}”?`, message: 'O cargo será removido de todos os usuários que o possuem.', confirmLabel: 'Excluir', danger: true, typeToConfirm: r.key })) return
  if (await withFeedback(() => api.request(DELETE_ROLE, { id: r.id }), 'Cargo excluído.')) await list.refresh()
}
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Cargos e permissões</h1>
      <UiButton
        variant="primary"
        :icon="Plus"
        @click="edit('new')"
      >
        Novo cargo
      </UiButton>
    </div>
    <StateBlock
      :pending="list.pending.value && !list.data.value"
      :error="list.error.value"
      @retry="list.refresh"
    >
      <UiDialog
        v-model:open="editorOpen"
        :title="editing === 'new' ? 'Novo cargo' : editing ? `Editar “${editing.name}”` : ''"
        size="lg"
        persistent
      >
        <form
          v-if="editing"
          @submit.prevent="save"
        >
          <p
            v-if="generalError"
            class="alert alert-error"
            role="alert"
          >
            {{ errorMessage(error) }}
          </p>
          <div class="grid-2">
            <div
              v-if="editing === 'new'"
              class="field"
            >
              <label for="chave">Chave *</label>
              <input
                id="chave"
                v-model="form.key"
                class="input"
                maxlength="40"
                required
                placeholder="ex.: revisor"
                :aria-invalid="!!fieldError('key')"
              >
              <span class="field-error">{{ fieldError('key') }}</span>
            </div>
            <div class="field">
              <label for="nome">Nome *</label>
              <input
                id="nome"
                v-model="form.name"
                class="input"
                maxlength="80"
                required
                :aria-invalid="!!fieldError('name')"
              >
              <span class="field-error">{{ fieldError('name') }}</span>
            </div>
          </div>
          <div class="field">
            <label for="descricao">Descrição</label>
            <input
              id="descricao"
              v-model="form.description"
              class="input"
              maxlength="300"
            >
          </div>
          <fieldset class="perms">
            <legend class="label">
              Permissões
            </legend>
            <label
              v-for="p in list.data.value?.permissions"
              :key="p.key"
            >
              <input
                v-model="form.permissions"
                type="checkbox"
                :value="p.key"
              >
              <code>{{ p.key }}</code> <span class="muted">{{ p.description }}</span>
            </label>
          </fieldset>
          <div class="actions">
            <UiButton
              variant="ghost"
              @click="editing = null"
            >
              Cancelar
            </UiButton>
            <UiButton
              type="submit"
              variant="primary"
              :disabled="!form.name.trim() || (editing === 'new' && !form.key.trim())"
            >
              Salvar
            </UiButton>
          </div>
        </form>
      </UiDialog>

      <UiDataTable
        :columns="COLUMNS"
        :rows="list.data.value?.roles ?? []"
        :row-key="r => r.id"
        :loading="list.pending.value"
        :density-toggle="false"
        label="Cargos"
      >
        <template #cell-name="{ row }">
          <strong>{{ row.name }}</strong>
          <UiBadge
            v-if="row.isSystem"
            class="system"
          >
            sistema
          </UiBadge>
          <div class="cell-sub">
            <code>{{ row.key }}</code> · {{ row.description }}
          </div>
        </template>
        <template #cell-permissions="{ row }">
          <span class="perm-list">
            <code
              v-for="p in row.permissions"
              :key="p"
            >{{ p }}</code>
          </span>
        </template>
        <template #cell-actions="{ row }">
          <span class="row-actions">
            <UiButton
              size="sm"
              variant="ghost"
              @click="edit(row)"
            >
              Editar<span class="sr-only"> {{ row.name }}</span>
            </UiButton>
            <UiButton
              v-if="!row.isSystem"
              size="sm"
              variant="danger"
              @click="remove(row)"
            >
              Excluir<span class="sr-only"> {{ row.name }}</span>
            </UiButton>
          </span>
        </template>
      </UiDataTable>
    </StateBlock>
  </div>
</template>

<style scoped>
.actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
}

.system {
  margin-left: var(--space-1);
}

.perms {
  display: grid;
  gap: var(--space-1);
  max-height: 45vh;
  margin: 0 0 var(--space-4);
  padding: 0;
  overflow-y: auto;
  border: 0;
}

.perm-list {
  display: flex;
  flex-wrap: wrap;
  white-space: normal;
  gap: var(--space-1);
}

.perm-list code {
  padding: 0 var(--space-1);
  border-radius: var(--radius-xs);
  background: var(--surface-2);
  font-size: var(--text-xs);
}
</style>
