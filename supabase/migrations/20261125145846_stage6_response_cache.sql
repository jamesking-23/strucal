create extension if not exists vector with schema extensions;

-- Shared semantic cache for answers to general (non-personal) questions. Written and read only by the assistant Edge Function (service role).
create table public.response_cache (
  id uuid primary key default gen_random_uuid(),
  query_text text not null check (char_length(query_text) between 3 and 500),
  embedding extensions.vector(384) not null,
  response_text text not null check (char_length(response_text) between 1 and 6000),
  source_fact_ids text[] not null default '{}',
  key_numbers jsonb not null default '[]'::jsonb,
  created_by uuid references auth.users(id) on delete set null,
  created_at timestamptz not null default now(),
  last_used_at timestamptz not null default now(),
  hit_count integer not null default 0
);
create index response_cache_embedding_idx on public.response_cache using hnsw (embedding extensions.vector_cosine_ops);
create index response_cache_lru_idx on public.response_cache (last_used_at);
create index response_cache_facts_idx on public.response_cache using gin (source_fact_ids);
alter table public.response_cache enable row level security;
revoke all on public.response_cache from anon, authenticated;

-- Best cached answer at or above the similarity threshold whose key numbers/conditions are identical (stored sorted).
create function public.match_response_cache(p_embedding extensions.vector(384), p_threshold double precision, p_key_numbers jsonb)
returns table (id uuid, response_text text, similarity double precision, source_fact_ids text[])
language sql stable security definer set search_path = public, extensions as $$
  select c.id, c.response_text, 1 - (c.embedding <=> p_embedding) as similarity, c.source_fact_ids
  from public.response_cache c
  where c.key_numbers = p_key_numbers and 1 - (c.embedding <=> p_embedding) >= p_threshold
  order by c.embedding <=> p_embedding
  limit 1;
$$;

create function public.touch_response_cache(p_id uuid) returns void language sql security definer set search_path = public as $$
  update public.response_cache set last_used_at = now(), hit_count = hit_count + 1 where id = p_id;
$$;

-- LRU cap: keep the most recently used p_cap entries.
create function public.trim_response_cache(p_cap integer default 10000) returns integer language plpgsql security definer set search_path = public as $$
declare v_n integer;
begin
  delete from public.response_cache where id in (select id from public.response_cache order by last_used_at desc, created_at desc offset greatest(p_cap, 1));
  get diagnostics v_n = row_count;
  return v_n;
end $$;

-- Remove every cached answer that was built from a fact which has since changed.
create function public.invalidate_cache_by_fact(p_fact_id text) returns integer language plpgsql security definer set search_path = public as $$
declare v_n integer;
begin
  delete from public.response_cache where p_fact_id = any (source_fact_ids);
  get diagnostics v_n = row_count;
  return v_n;
end $$;

create function public.store_response_cache(p_query text, p_embedding extensions.vector(384), p_response text, p_facts text[], p_numbers jsonb, p_user uuid)
returns uuid language plpgsql security definer set search_path = public, extensions as $$
declare v_id uuid;
begin
  insert into public.response_cache (query_text, embedding, response_text, source_fact_ids, key_numbers, created_by)
  values (left(p_query, 500), p_embedding, left(p_response, 6000), coalesce(p_facts, '{}'), coalesce(p_numbers, '[]'::jsonb), p_user)
  returning id into v_id;
  perform public.trim_response_cache(10000);
  return v_id;
end $$;

revoke execute on function public.match_response_cache(extensions.vector, double precision, jsonb), public.touch_response_cache(uuid), public.trim_response_cache(integer), public.invalidate_cache_by_fact(text), public.store_response_cache(text, extensions.vector, text, text[], jsonb, uuid) from public, anon, authenticated;
grant execute on function public.match_response_cache(extensions.vector, double precision, jsonb), public.touch_response_cache(uuid), public.trim_response_cache(integer), public.invalidate_cache_by_fact(text), public.store_response_cache(text, extensions.vector, text, text[], jsonb, uuid) to service_role;
