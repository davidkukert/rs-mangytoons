# 0004 — Mídia em storage S3 com URLs assinadas

## Contexto
Capas e páginas são o maior volume de dados. A API não deve depender do
filesystem local, e credenciais de storage não podem chegar aos clientes.

## Decisão
- Storage compatível com S3 (RustFS no ambiente local; AWS S3, R2, MinIO,
  etc. em produção). O bucket é **privado**.
- Upload passa pela API (GraphQL multipart). A API valida **tipo real**
  (magic bytes: JPEG, PNG, WebP, GIF, AVIF, TIFF, BMP), tamanho máximo e dimensões antes de
  gravar. Nomes de arquivo do cliente nunca viram chave de objeto.
- Chaves: `works/<work_id>/cover/<media_id>.<ext>` e
  `works/<work_id>/chapters/<chapter_id>/<media_id>.<ext>`.
- A imagem é convertida para **WebP** (qualidade 90) antes de gravar, e o arquivo
  enviado não é guardado (decisão de 2026-12-27; vale para as novas). Exceções em
  [`docs/api/README.md`](../api/README.md#uploads).
- O banco guarda apenas metadados (`media`): chave, tipo, bytes, largura,
  altura, SHA-256.
- Leitura por **URLs pré-assinadas** (SigV4) com expiração configurável. A
  hora de assinatura é arredondada para janelas fixas, de modo que a mesma
  imagem tenha a mesma URL durante a janela (cache do navegador/CDN).

## Consequências
- O tráfego de upload passa pela API (simples e seguro; adequado ao volume
  administrativo). Upload direto ao bucket pode ser adicionado depois.
- A implementação usa um trait `ObjectStorage`, com versão em memória para
  testes.
