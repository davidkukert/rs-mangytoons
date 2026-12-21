-- Development catalog seed: fictional works only. Idempotent (fixed IDs).

INSERT INTO genres (id, slug, name, description) VALUES
    ('0193f000-0000-7000-8000-000000000101', 'acao', 'Ação', 'Lutas, perseguições e adrenalina'),
    ('0193f000-0000-7000-8000-000000000102', 'aventura', 'Aventura', 'Jornadas e descobertas'),
    ('0193f000-0000-7000-8000-000000000103', 'comedia', 'Comédia', 'Histórias para rir'),
    ('0193f000-0000-7000-8000-000000000104', 'drama', 'Drama', 'Conflitos e emoções intensas'),
    ('0193f000-0000-7000-8000-000000000105', 'fantasia', 'Fantasia', 'Mundos mágicos'),
    ('0193f000-0000-7000-8000-000000000106', 'romance', 'Romance', 'Relações e sentimentos'),
    ('0193f000-0000-7000-8000-000000000107', 'ficcao-cientifica', 'Ficção científica', 'Tecnologia e futuro'),
    ('0193f000-0000-7000-8000-000000000108', 'slice-of-life', 'Slice of life', 'O cotidiano'),
    ('0193f000-0000-7000-8000-000000000109', 'misterio', 'Mistério', 'Enigmas e investigações')
ON CONFLICT (id) DO NOTHING;

INSERT INTO categories (id, slug, name, description) VALUES
    ('0193f000-0000-7000-8000-000000000201', 'shounen', 'Shounen', 'Público jovem masculino'),
    ('0193f000-0000-7000-8000-000000000202', 'seinen', 'Seinen', 'Público adulto'),
    ('0193f000-0000-7000-8000-000000000203', 'shoujo', 'Shoujo', 'Público jovem feminino'),
    ('0193f000-0000-7000-8000-000000000204', 'josei', 'Josei', 'Público adulto feminino')
ON CONFLICT (id) DO NOTHING;

INSERT INTO tags (id, slug, name) VALUES
    ('0193f000-0000-7000-8000-000000000301', 'magia', 'Magia'),
    ('0193f000-0000-7000-8000-000000000302', 'escola', 'Escola'),
    ('0193f000-0000-7000-8000-000000000303', 'artes-marciais', 'Artes marciais'),
    ('0193f000-0000-7000-8000-000000000304', 'cyberpunk', 'Cyberpunk'),
    ('0193f000-0000-7000-8000-000000000305', 'culinaria', 'Culinária'),
    ('0193f000-0000-7000-8000-000000000306', 'dragoes', 'Dragões')
ON CONFLICT (id) DO NOTHING;

INSERT INTO creators (id, slug, name, bio) VALUES
    ('0193f000-0000-7000-8000-000000000401', 'aiko-tanabe', 'Aiko Tanabe', 'Autora fictícia de exemplo.'),
    ('0193f000-0000-7000-8000-000000000402', 'min-jun-park', 'Min-jun Park', 'Artista fictício de exemplo.'),
    ('0193f000-0000-7000-8000-000000000403', 'lin-wei', 'Lin Wei', 'Autor e artista fictício.'),
    ('0193f000-0000-7000-8000-000000000404', 'helena-moura', 'Helena Moura', 'Roteirista fictícia.')
ON CONFLICT (id) DO NOTHING;

INSERT INTO works (id, slug, title, alt_titles, synopsis, work_type, status, publication_status,
                   original_language, origin_country, release_year, content_rating, reading_direction,
                   search_text, view_count, published_at, last_chapter_at) VALUES
    ('0193f000-0000-7000-8000-000000000501', 'a-lamina-do-crepusculo', 'A Lâmina do Crepúsculo',
     '{"Twilight Edge"}', 'Uma espadachim aprendiz descobre que sua lâmina guarda a memória de mil batalhas.',
     'manga', 'ongoing', 'published', 'ja', 'JP', 2024, 'safe', 'rtl',
     'a lâmina do crepúsculo twilight edge', 1520, now() - interval '200 days', now() - interval '2 days'),
    ('0193f000-0000-7000-8000-000000000502', 'jardim-de-neon', 'Jardim de Neon',
     '{"Neon Garden"}', 'Em uma metrópole sem céu, uma botânica hacker cultiva a última floresta do mundo.',
     'manhwa', 'ongoing', 'published', 'ko', 'KR', 2025, 'safe', 'vertical',
     'jardim de neon neon garden', 3410, now() - interval '120 days', now() - interval '1 day'),
    ('0193f000-0000-7000-8000-000000000503', 'o-ultimo-dragao-de-jade', 'O Último Dragão de Jade',
     '{"The Last Jade Dragon"}', 'Um discípulo de cultivo precisa proteger o ovo do último dragão de jade.',
     'manhua', 'completed', 'published', 'zh', 'CN', 2021, 'safe', 'vertical',
     'o último dragão de jade the last jade dragon', 980, now() - interval '600 days', now() - interval '90 days'),
    ('0193f000-0000-7000-8000-000000000504', 'cafe-na-lua', 'Café na Lua',
     '{}', 'A barista do único café da base lunar ouve as histórias de quem está longe de casa.',
     'manga', 'hiatus', 'published', 'ja', 'JP', 2023, 'safe', 'rtl',
     'café na lua', 410, now() - interval '400 days', now() - interval '30 days'),
    ('0193f000-0000-7000-8000-000000000505', 'rascunho-sem-titulo', 'Rascunho Sem Título',
     '{}', 'Obra em preparação (rascunho não publicado).',
     'comic', 'upcoming', 'draft', 'pt-BR', 'BR', NULL, 'safe', 'ltr',
     'rascunho sem título', 0, NULL, NULL)
ON CONFLICT (id) DO NOTHING;

INSERT INTO work_creators (work_id, creator_id, role, position) VALUES
    ('0193f000-0000-7000-8000-000000000501', '0193f000-0000-7000-8000-000000000401', 'author', 0),
    ('0193f000-0000-7000-8000-000000000501', '0193f000-0000-7000-8000-000000000401', 'artist', 0),
    ('0193f000-0000-7000-8000-000000000502', '0193f000-0000-7000-8000-000000000404', 'author', 0),
    ('0193f000-0000-7000-8000-000000000502', '0193f000-0000-7000-8000-000000000402', 'artist', 0),
    ('0193f000-0000-7000-8000-000000000503', '0193f000-0000-7000-8000-000000000403', 'author', 0),
    ('0193f000-0000-7000-8000-000000000503', '0193f000-0000-7000-8000-000000000403', 'artist', 0),
    ('0193f000-0000-7000-8000-000000000504', '0193f000-0000-7000-8000-000000000401', 'author', 0),
    ('0193f000-0000-7000-8000-000000000504', '0193f000-0000-7000-8000-000000000402', 'artist', 0)
ON CONFLICT DO NOTHING;

INSERT INTO work_genres (work_id, genre_id) VALUES
    ('0193f000-0000-7000-8000-000000000501', '0193f000-0000-7000-8000-000000000101'),
    ('0193f000-0000-7000-8000-000000000501', '0193f000-0000-7000-8000-000000000105'),
    ('0193f000-0000-7000-8000-000000000502', '0193f000-0000-7000-8000-000000000107'),
    ('0193f000-0000-7000-8000-000000000502', '0193f000-0000-7000-8000-000000000104'),
    ('0193f000-0000-7000-8000-000000000503', '0193f000-0000-7000-8000-000000000102'),
    ('0193f000-0000-7000-8000-000000000503', '0193f000-0000-7000-8000-000000000105'),
    ('0193f000-0000-7000-8000-000000000504', '0193f000-0000-7000-8000-000000000108'),
    ('0193f000-0000-7000-8000-000000000504', '0193f000-0000-7000-8000-000000000103')
ON CONFLICT DO NOTHING;

INSERT INTO work_categories (work_id, category_id) VALUES
    ('0193f000-0000-7000-8000-000000000501', '0193f000-0000-7000-8000-000000000201'),
    ('0193f000-0000-7000-8000-000000000502', '0193f000-0000-7000-8000-000000000202'),
    ('0193f000-0000-7000-8000-000000000503', '0193f000-0000-7000-8000-000000000201'),
    ('0193f000-0000-7000-8000-000000000504', '0193f000-0000-7000-8000-000000000204')
ON CONFLICT DO NOTHING;

INSERT INTO work_tags (work_id, tag_id) VALUES
    ('0193f000-0000-7000-8000-000000000501', '0193f000-0000-7000-8000-000000000303'),
    ('0193f000-0000-7000-8000-000000000502', '0193f000-0000-7000-8000-000000000304'),
    ('0193f000-0000-7000-8000-000000000503', '0193f000-0000-7000-8000-000000000306'),
    ('0193f000-0000-7000-8000-000000000503', '0193f000-0000-7000-8000-000000000301'),
    ('0193f000-0000-7000-8000-000000000504', '0193f000-0000-7000-8000-000000000305')
ON CONFLICT DO NOTHING;

-- Three published chapters per published work (pages are added by `api seed`).
INSERT INTO chapters (id, work_id, number, title, language, position, publication_status, published_at)
SELECT
    ('0193f000-0000-7000-8000-' || lpad(to_hex(1536 + (w.n - 1) * 16 + c.n), 12, '0'))::uuid,
    w.id, c.n, 'Capítulo ' || c.n, 'pt-BR', c.n, 'published', now() - make_interval(days => 10 - c.n)
FROM (VALUES
        ('0193f000-0000-7000-8000-000000000501'::uuid, 1),
        ('0193f000-0000-7000-8000-000000000502'::uuid, 2),
        ('0193f000-0000-7000-8000-000000000503'::uuid, 3),
        ('0193f000-0000-7000-8000-000000000504'::uuid, 4)
     ) AS w(id, n)
CROSS JOIN generate_series(1, 3) AS c(n)
ON CONFLICT (id) DO NOTHING;
