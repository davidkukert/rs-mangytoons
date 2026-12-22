<script setup lang="ts">
import { Megaphone, Plus } from 'lucide-vue-next'
import { ANNOUNCEMENTS, DELETE_ANNOUNCEMENT, SAVE_ANNOUNCEMENT } from '~/graphql/operations'
import { fromLocalInput, timeZoneLabel, toLocalInput } from '~/utils/schedule'
import { announcementErrors, announcementState, type AnnouncementForm, type AnnouncementRow, type FormErrors } from '~/utils/showcase'

/** Notices shown to every reader between two dates. */
const api = useApi()
const toast = useToast()
const { confirm } = useConfirm()
const { data, pending, error, refresh } = useAsync(() => api.request<{ announcements: AnnouncementRow[] }>(ANNOUNCEMENTS))
const rows = computed(() => data.value?.announcements ?? [])

const STATE = {
  active: { label: 'No ar', class: 'ok' },
  scheduled: { label: 'Agendado', class: 'badge-accent' },
  ended: { label: 'Encerrado', class: '' },
}
const COLUMNS: UiColumn[] = [
  { key: 'message', label: 'Aviso', block: true },
  { key: 'state', label: 'Situação' },
  { key: 'startsAt', label: 'Início' },
  { key: 'endsAt', label: 'Fim' },
  { key: 'actions', label: 'Ações', hideLabel: true, align: 'end' },
]

const open = ref(false)
const editing = ref<string | null>(null)
const form = reactive<AnnouncementForm>({ message: '', tone: 'INFO', linkUrl: '', linkLabel: '', startsAt: '', endsAt: '' })
// problems show after the first try to save, and go away as they are fixed
const tried = ref(false)
const errors = computed<FormErrors>(() => (tried.value ? announcementErrors(form) : {}))
const formError = ref<string | null>(null)
const saving = ref(false)
const zone = timeZoneLabel()

function edit(a: AnnouncementRow | null) {
  editing.value = a?.id ?? null
  Object.assign(form, {
    message: a?.message ?? '',
    tone: a?.tone ?? 'INFO',
    linkUrl: a?.linkUrl ?? '',
    linkLabel: a?.linkLabel ?? '',
    startsAt: a ? toLocalInput(new Date(a.startsAt)) : '',
    endsAt: a?.endsAt ? toLocalInput(new Date(a.endsAt)) : '',
  })
  tried.value = false
  formError.value = null
  open.value = true
}

async function save() {
  tried.value = true
  if (Object.keys(errors.value).length) return
  saving.value = true
  formError.value = null
  try {
    await api.request(SAVE_ANNOUNCEMENT, {
      id: editing.value,
      i: {
        message: form.message.trim(),
        tone: form.tone,
        linkUrl: form.linkUrl.trim() || null,
        linkLabel: form.linkLabel.trim() || null,
        startsAt: (fromLocalInput(form.startsAt) ?? new Date()).toISOString(),
        endsAt: fromLocalInput(form.endsAt)?.toISOString() ?? null,
      },
    })
    toast.ok('Aviso salvo.')
    open.value = false
    await refresh()
  }
  catch (e) {
    formError.value = errorMessage(e)
  }
  finally {
    saving.value = false
  }
}

async function end(a: AnnouncementRow) {
  const { message, tone, linkUrl, linkLabel, startsAt } = a
  if (await withFeedback(() => api.request(SAVE_ANNOUNCEMENT, { id: a.id, i: { message, tone, linkUrl, linkLabel, startsAt, endsAt: new Date().toISOString() } }), 'Aviso encerrado.')) await refresh()
}
async function remove(a: AnnouncementRow) {
  if (!await confirm({ title: 'Excluir o aviso?', message: `“${a.message}” sai do site e desta lista.`, confirmLabel: 'Excluir', danger: true })) return
  if (await withFeedback(() => api.request(DELETE_ANNOUNCEMENT, { id: a.id }), 'Aviso excluído.')) await refresh()
}
</script>

<template>
  <StateBlock
    :pending="pending && !data"
    :error="error"
    @retry="refresh"
  >
    <div class="top">
      <p class="muted lead">
        Uma faixa no topo do site, que cada leitor pode fechar. Com mais de um no ar, aparece um por vez, do mais recente ao mais antigo.
      </p>
      <UiButton
        variant="primary"
        :icon="Plus"
        @click="edit(null)"
      >
        Novo aviso
      </UiButton>
    </div>
    <UiDataTable
      :columns="COLUMNS"
      :rows="rows"
      :row-key="a => a.id"
      :density-toggle="false"
      label="Avisos"
      empty-title="Nenhum aviso ainda"
      empty-description="Use para novidades, pausas e manutenções."
      :empty-icon="Megaphone"
    >
      <template #cell-message="{ row }">
        {{ row.message }}
      </template>
      <template #cell-state="{ row }">
        <span
          class="badge"
          :class="STATE[announcementState(row)].class"
        >{{ STATE[announcementState(row)].label }}</span>
      </template>
      <template #cell-startsAt="{ row }">
        {{ formatDateTime(row.startsAt) }}
      </template>
      <template #cell-endsAt="{ row }">
        {{ row.endsAt ? formatDateTime(row.endsAt) : 'Até encerrar' }}
      </template>
      <template #cell-actions="{ row }">
        <span class="row-actions">
          <UiButton
            v-if="announcementState(row) === 'active'"
            size="sm"
            variant="ghost"
            @click="end(row)"
          >
            Encerrar<span class="sr-only">: {{ row.message }}</span>
          </UiButton>
          <UiButton
            size="sm"
            variant="ghost"
            @click="edit(row)"
          >
            Editar<span class="sr-only">: {{ row.message }}</span>
          </UiButton>
          <UiButton
            size="sm"
            variant="danger"
            @click="remove(row)"
          >
            Excluir<span class="sr-only">: {{ row.message }}</span>
          </UiButton>
        </span>
      </template>
    </UiDataTable>

    <UiDialog
      v-model:open="open"
      :title="editing ? 'Editar aviso' : 'Novo aviso'"
      size="md"
      persistent
    >
      <form
        id="announcement-form"
        novalidate
        @submit.prevent="save"
      >
        <p
          v-if="formError"
          class="alert alert-error"
          role="alert"
        >
          {{ formError }}
        </p>
        <UiField
          label="Mensagem"
          :hint="`${form.message.length}/300`"
          :error="errors.message"
          required
        >
          <UiTextarea
            v-model="form.message"
            rows="3"
            maxlength="300"
          />
        </UiField>
        <UiField label="Tipo">
          <template #default="{ id }">
            <select
              :id="id"
              v-model="form.tone"
              class="input"
            >
              <option value="INFO">
                Informação
              </option>
              <option value="WARNING">
                Atenção
              </option>
            </select>
          </template>
        </UiField>
        <div class="grid-2">
          <UiField
            label="Link (opcional)"
            hint="/catalogo ou https://…"
            :error="errors.linkUrl"
          >
            <UiInput
              v-model="form.linkUrl"
              maxlength="500"
            />
          </UiField>
          <UiField
            label="Texto do link"
            :error="errors.linkLabel"
          >
            <UiInput
              v-model="form.linkLabel"
              maxlength="40"
            />
          </UiField>
          <UiField
            label="Início"
            hint="Vazio: agora"
            :error="errors.startsAt"
          >
            <UiInput
              v-model="form.startsAt"
              type="datetime-local"
            />
          </UiField>
          <UiField
            label="Fim"
            hint="Vazio: até você encerrar"
            :error="errors.endsAt"
          >
            <UiInput
              v-model="form.endsAt"
              type="datetime-local"
            />
          </UiField>
        </div>
        <p class="hint">
          Fuso horário: {{ zone }}
        </p>
      </form>
      <template #footer>
        <UiButton @click="open = false">
          Cancelar
        </UiButton>
        <UiButton
          variant="primary"
          type="submit"
          form="announcement-form"
          :loading="saving"
        >
          Salvar
        </UiButton>
      </template>
    </UiDialog>
  </StateBlock>
</template>

<style scoped>
.top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}

.lead {
  flex: 1 1 16rem;
  max-width: 60ch;
  margin: 0;
}
</style>
