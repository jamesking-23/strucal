create or replace function public.touch_response_cache(p_id uuid) returns void language sql security definer set search_path = public as $$
  update public.response_cache set last_used_at = clock_timestamp(), hit_count = hit_count + 1 where id = p_id;
$$;
revoke execute on function public.touch_response_cache(uuid) from public, anon, authenticated;
grant execute on function public.touch_response_cache(uuid) to service_role;
