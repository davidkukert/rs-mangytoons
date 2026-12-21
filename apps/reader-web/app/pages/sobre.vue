<script setup lang="ts">
useHead({ title: 'Sobre — Mangytoons' })
</script>

<template>
  <article class="prose">
    <p class="eyebrow">
      Mangytoons
    </p>
    <h1>Sobre</h1>
    <p>
      O Mangytoons é uma plataforma para ler mangás, manhwas, manhuas e outros
      quadrinhos em qualquer tela: no celular, com leitura vertical, ou no
      computador, página a página.
    </p>
    <h2>O que você encontra aqui</h2>
    <ul>
      <li>Catálogo com busca e filtros por tipo, situação e gênero.</li>
      <li>Biblioteca pessoal, favoritos e histórico de leitura.</li>
      <li>Progresso salvo e retomado em qualquer dispositivo.</li>
      <li>Leitura vertical ou paginada, com temas claro, escuro e sépia.</li>
    </ul>
    <h2>Conteúdo</h2>
    <p>
      Publicamos apenas obras próprias, licenciadas ou com autorização dos
      autores. Se você identificar algum conteúdo publicado sem autorização,
      fale com a equipe responsável por esta instância.
    </p>
    <p>
      <UiButton
        to="/catalogo"
        variant="primary"
      >
        Explorar o catálogo
      </UiButton>
    </p>
  </article>
</template>

<style scoped>
.prose {
  max-width: 42rem;
  margin-inline: auto;
}

.prose h1 {
  margin-top: var(--space-1);
  font-size: var(--text-4xl);
}

.prose h2 {
  margin-top: var(--space-8);
  font-size: var(--text-xl);
}

.prose p,
.prose li {
  color: var(--fg);
  line-height: var(--leading-normal);
}

.prose li + li {
  margin-top: var(--space-1);
}
</style>
