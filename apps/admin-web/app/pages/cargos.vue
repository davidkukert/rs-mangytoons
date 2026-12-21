<script setup lang="ts">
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
async function remove(r: Role) {
  if (!await confirm({ title: `Excluir o cargo “${r.name}”?`, message: 'O cargo será removido de todos os usuários que o possuem.', confirmLabel: 'Excluir', danger: true, typeToConfirm: r.key })) return
  if (await withFeedback(() => api.request(DELETE_ROLE, { id: r.id }), 'Cargo excluído.')) await list.refresh()
}
</script>

<template>
  <div>
    <div class="row spread">
      <h1>Cargos e permissões</h1>
      <button
        class="btn btn-primary"
        @click="edit('new')"
      >
        Novo cargo
      </button>
    </div>
    <StateBlock
      :pending="list.pending.value && !list.data.value"
      :error="list.error.value"
      @retry="list.refresh"
    >
      <form
        v-if="editing"
        class="card block"
        @submit.prevent="save"
      >
        <h2>{{ editing === 'new' ? 'Novo cargo' : `Editar “${editing.name}”` }}</h2>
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
        <div class="row">
          <button
            class="btn btn-primary"
            :disabled="!form.name.trim() || (editing === 'new' && !form.key.trim())"
          >
            Salvar
          </button>
          <button
            type="button"
            class="btn"
            @click="editing = null"
          >
            Cancelar
          </button>
        </div>
      </form>

      <div class="table-wrap">
        <table class="table">
          <thead><tr><th>Cargo</th><th>Permissões</th><th><span class="sr-only">Ações</span></th></tr></thead>
          <tbody>
            <tr
              v-for="r in list.data.value?.roles"
              :key="r.id"
            >
              <td>
                <strong>{{ r.name }}</strong>
                <span
                  v-if="r.isSystem"
                  class="badge"
                >sistema</span>
                <div class="hint">
                  <code>{{ r.key }}</code> · {{ r.description }}
                </div>
              </td>
              <td class="perm-list">
                <code
                  v-for="p in r.permissions"
                  :key="p"
                >{{ p }}</code>
              </td>
              <td class="row">
                <button
                  class="btn btn-sm"
                  @click="edit(r)"
                >
                  Editar
                </button>
                <button
                  v-if="!r.isSystem"
                  class="btn btn-sm btn-danger"
                  @click="remove(r)"
                >
                  Excluir
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </StateBlock>
  </div>
</template>

<style scoped>
.block {
  margin-bottom: 1rem;
}

.block h2 {
  margin-top: 0;
}

.perms {
  border: 0;
  padding: 0;
  margin: 0 0 1rem;
  display: grid;
  gap: 0.3rem;
}

.perm-list {
  display: flex;
  flex-wrap: wrap;
  gap: 0.3rem;
}

.perm-list code {
  font-size: 0.8rem;
  background: var(--surface-2);
  padding: 0 0.3rem;
  border-radius: var(--radius-xs);
}
</style>
