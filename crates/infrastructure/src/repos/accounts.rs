//! What the law gives to the person: a copy of their data and the end of the
//! account.

use domain::Timestamp;
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

/// Everything kept about the person, without secrets (hashes, tokens) or data
/// of other people.
pub async fn export<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<serde_json::Value> {
    sqlx::query_scalar(
        "WITH list(name, rows) AS (VALUES \
          ('biblioteca', (SELECT jsonb_agg(jsonb_build_object('obra', w.title, 'situacao', e.status, 'desde', e.added_at) ORDER BY e.added_at) \
             FROM library_entries e JOIN works w ON w.id = e.work_id WHERE e.user_id = $1)), \
          ('favoritos', (SELECT jsonb_agg(jsonb_build_object('obra', w.title, 'em', f.created_at) ORDER BY f.created_at) \
             FROM favorites f JOIN works w ON w.id = f.work_id WHERE f.user_id = $1)), \
          ('leitura', (SELECT jsonb_agg(jsonb_build_object('obra', w.title, 'capitulo', c.number, 'pagina', h.page_number, \
               'terminado', h.completed, 'primeira_vez', h.first_read_at, 'ultima_vez', h.last_read_at) ORDER BY h.last_read_at) \
             FROM reading_history h JOIN works w ON w.id = h.work_id JOIN chapters c ON c.id = h.chapter_id WHERE h.user_id = $1)), \
          ('onde_parou', (SELECT jsonb_agg(jsonb_build_object('obra', w.title, 'capitulo', c.number, 'pagina', p.page_number, \
               'aparelho', p.device_id, 'em', p.updated_at) ORDER BY p.updated_at) \
             FROM reading_progress p JOIN works w ON w.id = p.work_id JOIN chapters c ON c.id = p.chapter_id WHERE p.user_id = $1)), \
          ('notas', (SELECT jsonb_agg(jsonb_build_object('obra', w.title, 'nota', r.score, 'em', r.updated_at) ORDER BY r.updated_at) \
             FROM ratings r JOIN works w ON w.id = r.work_id WHERE r.user_id = $1)), \
          ('listas', (SELECT jsonb_agg(jsonb_build_object('nome', l.title, 'descricao', l.description, 'publica', l.is_public, 'criada_em', l.created_at, \
               'obras', (SELECT jsonb_agg(w.title ORDER BY i.position) FROM reading_list_works i JOIN works w ON w.id = i.work_id WHERE i.list_id = l.id)) \
               ORDER BY l.created_at) FROM reading_lists l WHERE l.user_id = $1)), \
          ('listas_de_que_participa', (SELECT jsonb_agg(jsonb_build_object('nome', l.title, 'desde', m.joined_at) ORDER BY m.joined_at) \
             FROM list_members m JOIN reading_lists l ON l.id = m.list_id WHERE m.user_id = $1)), \
          ('comentarios', (SELECT jsonb_agg(jsonb_build_object('texto', c.body, 'spoiler', c.spoiler, 'em', c.created_at, 'editado_em', c.edited_at) ORDER BY c.created_at) \
             FROM comments c WHERE c.user_id = $1 AND c.deleted_at IS NULL)), \
          ('relatos', (SELECT jsonb_agg(jsonb_build_object('obra', w.title, 'problema', r.kind, 'pagina', r.page_number, 'detalhes', r.details, \
               'situacao', r.status, 'em', r.created_at) ORDER BY r.created_at) FROM reports r JOIN works w ON w.id = r.work_id WHERE r.user_id = $1)), \
          ('denuncias', (SELECT jsonb_agg(d.x) FROM ( \
               SELECT jsonb_build_object('sobre', 'comentario', 'motivo', reason, 'em', created_at) AS x FROM comment_reports WHERE user_id = $1 \
               UNION ALL SELECT jsonb_build_object('sobre', 'lista', 'motivo', reason, 'em', created_at) FROM list_reports WHERE user_id = $1 \
               UNION ALL SELECT jsonb_build_object('sobre', 'grupo', 'motivo', reason, 'texto', details, 'em', created_at) FROM group_reports WHERE user_id = $1 \
               UNION ALL SELECT jsonb_build_object('sobre', 'perfil', 'motivo', reason, 'em', created_at) FROM profile_reports WHERE user_id = $1) d)), \
          ('perfil_publico', (SELECT jsonb_agg(jsonb_build_object('ligado', p.is_public, 'texto', p.bio, 'mostra_listas', p.show_lists, 'mostra_desde_quando', p.show_since)) \
             FROM profiles p WHERE p.user_id = $1)), \
          ('segue', (SELECT jsonb_agg(jsonb_build_object('nome', u.display_name, 'desde', f.created_at) ORDER BY f.created_at) \
             FROM follows f JOIN users u ON u.id = f.user_id WHERE f.follower_id = $1)), \
          ('grupos_de_traducao', (SELECT jsonb_agg(jsonb_build_object('grupo', g.name, 'papel', m.role, 'desde', m.joined_at, 'aparece_na_pagina', m.shown) ORDER BY m.created_at) \
             FROM group_members m JOIN scan_groups g ON g.id = m.group_id WHERE m.user_id = $1)), \
          ('segue_grupos', (SELECT jsonb_agg(jsonb_build_object('grupo', g.name, 'desde', f.created_at) ORDER BY f.created_at) \
             FROM group_follows f JOIN scan_groups g ON g.id = f.group_id WHERE f.user_id = $1)), \
          ('pedidos_de_grupo', (SELECT jsonb_agg(jsonb_build_object('nome', name, 'endereco', link, 'texto', note, 'situacao', status, 'em', created_at) ORDER BY created_at) \
             FROM group_requests WHERE user_id = $1)), \
          ('declaracoes_de_autorizacao', (SELECT jsonb_agg(jsonb_build_object('grupo', group_name, 'capitulo', subject, 'texto', statement, 'em', declared_at) ORDER BY declared_at) \
             FROM chapter_declarations WHERE user_id = $1)), \
          ('bloqueou', (SELECT jsonb_agg(jsonb_build_object('nome', u.display_name, 'desde', b.created_at) ORDER BY b.created_at) \
             FROM user_blocks b JOIN users u ON u.id = b.blocked_id WHERE b.user_id = $1)), \
          ('escolhas_de_avisos', (SELECT jsonb_agg(jsonb_build_object('assunto', topic, 'onde', channel, 'ligado', enabled)) \
             FROM notification_preferences WHERE user_id = $1)), \
          ('obras_silenciadas', (SELECT jsonb_agg(w.title) FROM notification_mutes m JOIN works w ON w.id = m.work_id WHERE m.user_id = $1)), \
          ('email_para_avisos', (SELECT jsonb_agg(jsonb_build_object('confirmado', confirmed_email, 'a_confirmar', pending_email)) \
             FROM email_settings WHERE user_id = $1)), \
          ('enderecos_de_push', (SELECT jsonb_agg(jsonb_build_object('endereco', p.endpoint, 'desde', p.created_at)) \
             FROM push_subscriptions p JOIN sessions s ON s.id = p.session_id WHERE s.user_id = $1)), \
          ('compras', (SELECT jsonb_agg(jsonb_build_object('pedido', id, 'item', plan_name, 'dias', days, 'moedas', coins, 'centavos', price_cents, 'situacao', status, \
               'pagamento', payment_ref, 'termos_aceitos', terms_version, 'criado_em', created_at, 'pago_em', paid_at, 'devolvido_em', refunded_at) ORDER BY created_at) \
             FROM orders WHERE user_id = $1)), \
          ('moedas', (SELECT jsonb_agg(jsonb_build_object('tipo', e.kind, 'compradas', e.bought, 'de_cortesia', e.given, 'pedido', e.order_id, \
               'obra', w.title, 'capitulo', c.number, 'motivo', e.note, 'em', e.created_at) ORDER BY e.created_at) \
             FROM coin_entries e LEFT JOIN chapters c ON c.id = e.chapter_id LEFT JOIN works w ON w.id = c.work_id WHERE e.user_id = $1)), \
          ('capitulos_liberados', (SELECT jsonb_agg(jsonb_build_object('obra', w.title, 'capitulo', c.number, 'em', k.created_at) ORDER BY k.created_at) \
             FROM chapter_unlocks k JOIN chapters c ON c.id = k.chapter_id JOIN works w ON w.id = c.work_id WHERE k.user_id = $1)), \
          ('renovacao', (SELECT jsonb_agg(jsonb_build_object('plano', p.name, 'desde', r.created_at)) \
             FROM renewals r JOIN plans p ON p.id = r.plan_id WHERE r.user_id = $1)), \
          ('acesso_de_assinante', (SELECT jsonb_agg(jsonb_build_object('de', starts_at, 'ate', ends_at, 'cortesia', order_id IS NULL) ORDER BY starts_at) \
             FROM access_periods WHERE user_id = $1)), \
          ('sessoes', (SELECT jsonb_agg(jsonb_build_object('navegador', user_agent, 'ip', ip, 'criada_em', created_at, 'ultimo_uso', last_used_at) ORDER BY created_at) \
             FROM sessions WHERE user_id = $1)), \
          ('verificacao_em_duas_etapas', (SELECT jsonb_agg(jsonb_build_object('ligada_em', enabled_at)) \
             FROM two_factor WHERE user_id = $1 AND enabled_at IS NOT NULL)), \
          ('aparelhos_conhecidos', (SELECT jsonb_agg(jsonb_build_object('ultima_entrada', last_seen_at) ORDER BY last_seen_at) \
             FROM known_devices WHERE user_id = $1)), \
          ('eventos_de_seguranca', (SELECT jsonb_agg(jsonb_build_object('evento', kind, 'ip', ip, 'navegador', user_agent, 'em', created_at) ORDER BY created_at) \
             FROM security_events WHERE user_id = $1))) \
         SELECT jsonb_build_object('gerado_em', now(), 'conta', (SELECT jsonb_build_object('email', email, 'usuario', username, 'nome', display_name, \
             'preferencias', preferences, 'criada_em', created_at, 'ultima_entrada', last_login_at) FROM users WHERE id = $1)) \
           || (SELECT jsonb_object_agg(name, COALESCE(rows, '[]'::jsonb)) FROM list)",
    )
    .bind(user)
    .fetch_one(db)
    .await
}

/// Erases the account. Purchases stay, without the person (tax records); so
/// do the reports of broken chapters. The rest goes by cascade.
pub async fn delete(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<bool> {
    // an erased comment keeps its place in the conversation, as when deleted by hand
    sqlx::query(
        "UPDATE comments SET body = '', words = '{}', queued_at = NULL, deleted_at = now() \
         WHERE user_id = $1 AND deleted_at IS NULL",
    )
    .bind(user)
    .execute(&mut *conn)
    .await?;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user)
        .execute(conn)
        .await
        .map(|r| r.rows_affected() > 0)
}

/// Access records (address and browser) are not kept forever: events, and
/// sessions that can no longer be used.
pub async fn forget_access<'e>(db: impl PgExecutor<'e>, before: Timestamp) -> sqlx::Result<()> {
    sqlx::query(
        "WITH e AS (DELETE FROM security_events WHERE created_at < $1), \
         d AS (DELETE FROM known_devices WHERE last_seen_at < $1) \
         DELETE FROM sessions WHERE last_used_at < $1 AND (revoked_at IS NOT NULL OR refresh_expires_at < now())",
    )
    .bind(before)
    .execute(db)
    .await
    .map(|_| ())
}
