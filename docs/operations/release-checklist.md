# Checklist de release

Copie esta lista para a issue ou o PR da versão e marque cada item.

## Antes da tag

- [ ] CI verde em `main`, incluindo:
  - fmt, clippy e testes Rust;
  - testes de autorização e de segurança;
  - frontends (lint, typecheck, testes, build);
  - `npm audit` e `cargo audit`;
  - E2E e acessibilidade;
  - aplicativo Android (build, lint, emulador).
- [ ] `scripts/check.sh` local sem erros.
- [ ] Atualização testada num banco da versão anterior, com dados: a versão nova migra, e a
      anterior continua lendo e gravando no banco migrado (rollback).
- [ ] Migrações novas revisadas:
  - compatíveis com a versão anterior da API (expand/contract);
  - `down.sql` presente;
  - índices criados sem bloquear tabelas grandes.
- [ ] `docs/api/schema.graphql` atualizado. Quebras de contrato, se houver,
      documentadas e coordenadas com os frontends.
- [ ] Variáveis de ambiente novas incluídas em `.env.example` e
      `deploy/env/*.env.example`.
- [ ] `CHANGELOG.md` atualizado e versão definida (`Cargo.toml`, workspace).
- [ ] Conteúdo de demonstração: nenhum material sem licença ou autorização foi
      incluído.

## Publicação

- [ ] `git tag -a vX.Y.Z -m "vX.Y.Z" && git push origin vX.Y.Z`.
- [ ] Workflow `Release images` verde. Imagens `api`, `reader` e `admin` publicadas
      com a tag `X.Y.Z`.

## Staging

- [ ] Deploy das novas tags em staging (ver [deploy](deploy.md#atualização-deploy-de-uma-nova-versão)).
- [ ] `migrate` terminou com código 0. Todos os serviços estão `healthy`.
- [ ] `deploy/scripts/smoke.mjs` sem falhas, com uma conta de leitor de teste.
- [ ] Teste manual rápido:
  - cadastro, login e logout;
  - busca no catálogo;
  - leitura nos modos vertical e paginado;
  - progresso salvo;
  - no painel: criar uma obra com capa, um capítulo com páginas, publicar e ver
    no leitor.

## Produção

- [ ] Backup feito imediatamente antes (`deploy/scripts/backup.sh`) e copiado para
      fora do host.
- [ ] Deploy das novas tags. Para uma mudança só de frontend, apenas a imagem
      correspondente.
- [ ] Smoke test em produção sem falhas.
- [ ] Painéis e alertas acompanhados por 30 minutos: taxa de erro, p95, 429 e pool
      do banco.
- [ ] Rollback preparado: tags anteriores anotadas
      ([procedimento](deploy.md#rollback)).

## Aplicativo Android

> Usado num celular de verdade, com leitura em modo avião e push. O push não funciona na 0.7.1
> nem antes: publique só uma versão posterior.

- [ ] Num aparelho: entrar, ler, compartilhar, baixar um capítulo e abri-lo em modo avião.
- [ ] Push recebido com o aplicativo fechado; tocar nele abre a página certa.
- [ ] `https://localhost` em `CORS_ALLOWED_ORIGINS`.
- [ ] `scripts/android.sh release` com a chave de assinatura ([como](../frontend/android.md#publicar)).

## Periodicamente

- [ ] Teste de restauração mensal (`deploy/scripts/restore-test.sh`).
- [ ] Revisão de dependências (`cargo audit`, `npm audit`) e atualização das
      imagens base.
- [ ] Revisão de contas com cargos administrativos e da auditoria.
