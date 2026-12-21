# Changelog

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o
projeto usa [versionamento semântico](https://semver.org/lang/pt-BR/).

## [Não publicado]

### Leitor

- Nova identidade: logotipo, favicon, ícones de app (PWA) e manifesto.
- Cabeçalho redesenhado: navegação principal, busca com sugestões (obras e
  "ver todos os resultados") navegável por teclado, menu da conta com avatar e
  menu de tema; no tablet a busca abre em diálogo e, no celular, o cabeçalho
  ocupa uma linha só (56 px) e a navegação vai para uma barra inferior fixa.
- Tema escuro como padrão para novos visitantes, com a opção "Sistema" (segue o
  sistema operacional) além de claro, escuro e sépia.
- Rodapé com links úteis e as novas páginas "Sobre" e "Termos de uso".

### Design system

- Nova camada compartilhada `packages/ui` (Nuxt layer) usada pelo leitor e pelo
  painel: tokens de cor (claro, escuro e sépia), tipografia, espaçamento, raios,
  sombras e animações; fontes Inter e Bricolage Grotesque servidas pelo próprio
  app; componentes acessíveis (botões, campos, selos, chips, cartões, skeleton,
  estado vazio, diálogo, gaveta, menu, abas, tooltip e notificações) com Reka UI e
  ícones Lucide.
- O painel passa a usar a mesma paleta do leitor.
- Galeria dos componentes em `/_ui` (desenvolvimento e testes).
- `UiLogo`; `UiMenu` com itens marcáveis e títulos de seção; `UiDialog` com
  posicionamento no topo.
- Stylelint recusa cores, raios, sombras, fontes e z-index fora dos tokens.
- Teste de contraste WCAG AA dos tokens e axe da galeria nos três temas.
- Regressão visual com Playwright em contêiner, com dados gravados, para a galeria
  e as telas principais em celular, tablet e desktop.

## [0.1.0] - 2026-12-21

Primeira versão (MVP).

### Leitor

- Catálogo com busca, filtros por gênero, categoria, tag, tipo, status e
  classificação indicativa.
- Página da obra, com capítulos.
- Biblioteca com estados de leitura, favoritos, histórico e progresso
  sincronizado entre dispositivos.
- Visualizador nos modos vertical e paginado, com direção LTR ou RTL e temas claro,
  escuro e sépia.
- Cadastro, login, recuperação de senha, perfil e sessões.

### Painel administrativo

- Dashboard com indicadores e atividade.
- Obras: criação e edição, capa, criadores e taxonomias, publicação, arquivamento,
  lixeira e restauração em massa.
- Capítulos e volumes: rascunho e publicação, envio de páginas em lote,
  reordenação e histórico.
- Usuários, cargos e permissões, suspensão e encerramento de sessões.
- Auditoria de todas as operações administrativas.

### API

- GraphQL (Axum, async-graphql, SQLx/PostgreSQL), com:
  - paginação por cursor e erros padronizados;
  - limites de profundidade, complexidade e taxa;
  - dataloaders.
- Mídia em storage S3 compatível, com URLs assinadas e validação de imagens.
- Sessões com tokens opacos rotativos e senhas Argon2id.
- Permissões granulares e trilha de auditoria.
- Métricas Prometheus, cabeçalhos de segurança, health e readiness.

### Operação

- Imagens de produção, stack com proxy HTTPS, migrações no deploy, backups com
  teste de restauração, alertas, smoke test e documentação de deploy, rollback e
  recuperação.
- CI com testes Rust e frontends, auditoria de dependências, E2E e
  acessibilidade.

[0.1.0]: ../../releases/tag/v0.1.0
