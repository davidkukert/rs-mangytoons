<script setup lang="ts">
import { Fragment, h, type FunctionalComponent, type VNodeChild } from 'vue'
import { NuxtLink } from '#components'

/** A text written in the panel. The `contact` slot takes the place of `{contato}`. */
const props = defineProps<{ source: string }>()
const blocks = computed(() => parseRichText(props.source))

function render(parts: RichInline[]): VNodeChild[] {
  return parts.map((p) => {
    if (typeof p === 'string') return p
    if ('bold' in p) return h('strong', render(p.bold))
    if (/^https?:/i.test(p.href)) {
      return h('a', { href: p.href, target: '_blank', rel: 'noopener noreferrer' }, [...render(p.text), h('span', { class: 'sr-only' }, ' (abre em outra aba)')])
    }
    if (/^mailto:/i.test(p.href)) return h('a', { href: p.href }, render(p.text))
    return h(NuxtLink, { to: p.href }, () => render(p.text))
  })
}
const Inline: FunctionalComponent<{ parts: RichInline[] }> = p => h(Fragment, render(p.parts))
Inline.props = ['parts']
</script>

<template>
  <div class="ui-rich-text">
    <template
      v-for="(b, i) in blocks"
      :key="i"
    >
      <slot
        v-if="b.kind === 'contact'"
        name="contact"
      />
      <p v-else-if="b.kind === 'p'">
        <template
          v-for="(line, n) in b.lines"
          :key="n"
        >
          <br v-if="n">
          <Inline :parts="line" />
        </template>
      </p>
      <component
        :is="b.kind"
        v-else-if="b.kind === 'h2' || b.kind === 'h3'"
        :id="b.id"
      >
        <Inline :parts="b.text" />
      </component>
      <component
        :is="b.kind"
        v-else
      >
        <li
          v-for="(item, n) in b.items"
          :key="n"
        >
          <Inline :parts="item" />
        </li>
      </component>
    </template>
  </div>
</template>

<style>
.ui-rich-text {
  line-height: var(--leading-normal);
  overflow-wrap: anywhere;
}

.ui-rich-text h2 {
  margin-top: var(--space-8);
  font-size: var(--text-xl);
}

.ui-rich-text h3 {
  margin-top: var(--space-6);
  font-size: var(--text-lg);
}

.ui-rich-text li + li {
  margin-top: var(--space-1);
}
</style>
