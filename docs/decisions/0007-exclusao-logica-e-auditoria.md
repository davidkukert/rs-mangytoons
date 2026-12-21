# 0007 — Exclusão lógica e auditoria

## Contexto
Operações administrativas precisam ser recuperáveis e rastreáveis.

## Decisão
- Entidades administrativas (obras, criadores, gêneros, categorias, tags,
  volumes, capítulos, mídia, usuários) têm `deleted_at`. "Excluir" preenche o
  campo; "restaurar" limpa. Consultas públicas filtram `deleted_at IS NULL`.
- Unicidade (slug, número de capítulo...) usa índices únicos parciais
  `WHERE deleted_at IS NULL`; restaurar um item cujo slug foi reutilizado
  gera erro de conflito.
- Obras também têm `publication_status` (`draft`, `published`, `archived`);
  arquivar é diferente de excluir.
- Remoção física só com a permissão `content.purge`.
- `audit_logs` registra: operador, ação, tipo/ID da entidade, alterações
  (JSON com antes/depois), request ID e data. A gravação ocorre na mesma
  transação da alteração. Ações em massa geram um registro por item.

## Consequências
- Consultas precisam sempre considerar `deleted_at` — coberto por testes.
