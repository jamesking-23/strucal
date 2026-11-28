-- Stage 7: account tiers (developer / user), project-level roles, personal workspaces, developer console.
--
-- Model
--   * Every user has an account tier: 'developer' (full platform control) or 'user'.
--     jamesezra2002@gmail.com is the original developer; developers can promote or demote others.
--   * Organisations remain the workspace and audit boundary. A user without one gets a personal workspace
--     automatically when creating their first project.
--   * Projects carry their own roles (admin, approver, checker, designer, viewer). A project role, when present,
--     takes precedence; otherwise the organisation role maps onto a project role.
--   * The tier column is written only through set_account_tier (column grants stay limited to display_name).

-- ---------------------------------------------------------------- account tier
alter table public.profiles add column if not exists account_tier text not null default 'user' check (account_tier in ('developer', 'user'));

create or replace function private.is_developer() returns boolean language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.profiles where id = (select auth.uid()) and account_tier = 'developer');
$$;
revoke execute on function private.is_developer() from public, anon;
grant execute on function private.is_developer() to authenticated;

-- original developer: on sign-up and for an existing account
create or replace function public.handle_new_user() returns trigger language plpgsql security definer set search_path = '' as $$
begin
  insert into public.profiles (id, display_name, email, account_tier)
  values (
    new.id,
    coalesce(nullif(new.raw_user_meta_data ->> 'display_name', ''), split_part(new.email, '@', 1)),
    lower(coalesce(new.email, '')),
    case when lower(coalesce(new.email, '')) = 'jamesezra2002@gmail.com' then 'developer' else 'user' end
  );
  return new;
end $$;
revoke execute on function public.handle_new_user() from public, anon, authenticated;
update public.profiles set account_tier = 'developer' where email = 'jamesezra2002@gmail.com';

-- ---------------------------------------------------------------- project roles
do $$ begin
  create type public.project_role as enum ('admin', 'approver', 'checker', 'designer', 'viewer');
exception when duplicate_object then null; end $$;

create table if not exists public.project_members (
  project_id uuid not null references public.projects(id) on delete cascade,
  user_id uuid not null references auth.users(id) on delete cascade,
  role public.project_role not null,
  added_by uuid references auth.users(id) on delete set null,
  created_at timestamptz not null default now(),
  primary key (project_id, user_id)
);
create index if not exists project_members_user_idx on public.project_members (user_id);
alter table public.project_members enable row level security;
revoke all on public.project_members from anon, authenticated;
grant select on public.project_members to authenticated;

-- Effective project role of the caller: explicit project role, else mapped organisation role; developers act as admin.
create or replace function private.project_role(p_project uuid) returns public.project_role language sql stable security definer set search_path = '' as $$
  select case
    when exists (select 1 from public.profiles where id = (select auth.uid()) and account_tier = 'developer') then 'admin'::public.project_role
    else coalesce(
      (select pm.role from public.project_members pm where pm.project_id = p_project and pm.user_id = (select auth.uid())),
      (select case m.role
          when 'owner' then 'admin' when 'administrator' then 'admin' when 'project_manager' then 'admin'
          when 'designer' then 'designer' when 'student' then 'designer'
          when 'checker' then 'checker' when 'approver' then 'approver'
          else 'viewer' end::public.project_role
        from public.projects p join public.memberships m on m.org_id = p.org_id and m.user_id = (select auth.uid())
        where p.id = p_project)
    )
  end;
$$;
create or replace function private.can_view_project(p_project uuid) returns boolean language sql stable security definer set search_path = '' as $$
  select private.project_role(p_project) is not null;
$$;
create or replace function private.can_edit_project(p_project uuid) returns boolean language sql stable security definer set search_path = '' as $$
  select coalesce(private.project_role(p_project) in ('admin', 'designer'), false);
$$;
-- organisation of a project, revealed to anyone who may view the project (needed for audit logging)
create or replace function private.project_org(p_project uuid) returns uuid language sql stable security definer set search_path = '' as $$
  select p.org_id from public.projects p where p.id = p_project and private.can_view_project(p.id);
$$;
create or replace function private.revision_org(p_rev uuid) returns uuid language sql stable security definer set search_path = '' as $$
  select p.org_id from public.revisions r join public.projects p on p.id = r.project_id where r.id = p_rev and private.can_view_project(p.id);
$$;
create or replace function private.shares_project_or_org(p_user uuid) returns boolean language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.memberships a join public.memberships b on a.org_id = b.org_id where a.user_id = (select auth.uid()) and b.user_id = p_user)
      or exists (select 1 from public.project_members a join public.project_members b on a.project_id = b.project_id where a.user_id = (select auth.uid()) and b.user_id = p_user)
      or exists (select 1 from public.project_members a join public.projects p on p.id = a.project_id join public.memberships m on m.org_id = p.org_id
                 where (a.user_id = (select auth.uid()) and m.user_id = p_user) or (m.user_id = (select auth.uid()) and a.user_id = p_user));
$$;
revoke execute on function private.project_role(uuid), private.can_view_project(uuid), private.shares_project_or_org(uuid) from public, anon;
grant execute on function private.project_role(uuid), private.can_view_project(uuid), private.shares_project_or_org(uuid) to authenticated;

-- ---------------------------------------------------------------- policies (view by project access; developers see everything)
drop policy if exists org_select on public.organisations;
create policy org_select on public.organisations for select to authenticated using (private.is_member(id) or private.is_developer());
drop policy if exists mem_select on public.memberships;
create policy mem_select on public.memberships for select to authenticated using (private.is_member(org_id) or private.is_developer());
drop policy if exists prof_select on public.profiles;
create policy prof_select on public.profiles for select to authenticated using (id = (select auth.uid()) or private.shares_project_or_org(id) or private.is_developer());
drop policy if exists proj_select on public.projects;
create policy proj_select on public.projects for select to authenticated using (private.can_view_project(id));
drop policy if exists proj_update on public.projects;
create policy proj_update on public.projects for update to authenticated using (private.project_role(id) = 'admin') with check (private.project_role(id) = 'admin');
drop policy if exists draft_select on public.project_drafts;
create policy draft_select on public.project_drafts for select to authenticated using (private.can_view_project(project_id));
drop policy if exists draft_insert on public.project_drafts;
create policy draft_insert on public.project_drafts for insert to authenticated with check (private.can_edit_project(project_id));
drop policy if exists draft_update on public.project_drafts;
create policy draft_update on public.project_drafts for update to authenticated using (private.can_edit_project(project_id)) with check (private.can_edit_project(project_id));
drop policy if exists rev_select on public.revisions;
create policy rev_select on public.revisions for select to authenticated using (private.can_view_project(project_id));
drop policy if exists review_select on public.reviews;
create policy review_select on public.reviews for select to authenticated using (private.can_view_project((select r.project_id from public.revisions r where r.id = revision_id)));
drop policy if exists audit_select on public.audit_events;
create policy audit_select on public.audit_events for select to authenticated using (private.has_role(org_id, array['owner','administrator','auditor']::public.org_role[]) or private.is_developer());
drop policy if exists pm_select on public.project_members;
create policy pm_select on public.project_members for select to authenticated using (private.can_view_project(project_id));

-- ---------------------------------------------------------------- projects: personal workspace + creator becomes project admin
drop function if exists public.create_project(uuid, text, text);
create function public.create_project(p_org uuid, p_name text, p_description text default '') returns uuid language plpgsql security definer set search_path = '' as $$
declare v_id uuid; v_uid uuid := (select auth.uid()); v_org uuid := p_org; v_name text;
begin
  if v_uid is null then raise exception 'Sign in required'; end if;
  if char_length(btrim(coalesce(p_name, ''))) < 1 or char_length(p_name) > 160 then raise exception 'Project name must be 1-160 characters'; end if;
  if v_org is null then
    -- personal workspace: reuse the caller's own, else create one
    select o.id into v_org from public.organisations o join public.memberships m on m.org_id = o.id and m.user_id = v_uid and m.role = 'owner'
      where o.created_by = v_uid order by o.created_at limit 1;
    if v_org is null then
      select coalesce(nullif(display_name, ''), 'My') into v_name from public.profiles where id = v_uid;
      insert into public.organisations (name, created_by, require_mfa_approval) values (left(v_name || ' workspace', 120), v_uid, false) returning id into v_org;
      insert into public.memberships (org_id, user_id, role) values (v_org, v_uid, 'owner');
      perform public.log_event(v_org, 'organisation.created', 'organisation', v_org, jsonb_build_object('personal', true));
    end if;
  elsif not (private.has_role(v_org, array['owner','administrator','project_manager','designer','student']::public.org_role[]) or private.is_developer()) then
    raise exception 'Your role in this organisation cannot create projects';
  end if;
  insert into public.projects (org_id, name, description, created_by) values (v_org, btrim(p_name), coalesce(p_description, ''), v_uid) returning id into v_id;
  insert into public.project_drafts (project_id, updated_by) values (v_id, v_uid);
  insert into public.project_members (project_id, user_id, role, added_by) values (v_id, v_uid, 'admin', v_uid);
  perform public.log_event(v_org, 'project.created', 'project', v_id, jsonb_build_object('name', btrim(p_name)));
  return v_id;
end $$;

create or replace function public.add_project_member(p_project uuid, p_email text, p_role public.project_role) returns void language plpgsql security definer set search_path = '' as $$
declare v_target uuid; v_org uuid;
begin
  if coalesce(private.project_role(p_project) <> 'admin', true) then raise exception 'Only project admins can add members'; end if;
  select id into v_target from public.profiles where email = lower(btrim(p_email));
  if v_target is null then raise exception 'No registered user with that email. Ask them to create an account first.'; end if;
  if exists (select 1 from public.project_members where project_id = p_project and user_id = v_target) then raise exception 'Already a member of this project'; end if;
  insert into public.project_members (project_id, user_id, role, added_by) values (p_project, v_target, p_role, (select auth.uid()));
  select org_id into v_org from public.projects where id = p_project;
  perform public.log_event(v_org, 'project.member_added', 'project_member', v_target, jsonb_build_object('project', p_project, 'role', p_role));
end $$;

create or replace function public.set_project_member_role(p_project uuid, p_user uuid, p_role public.project_role) returns void language plpgsql security definer set search_path = '' as $$
declare v_old public.project_role; v_org uuid;
begin
  if coalesce(private.project_role(p_project) <> 'admin', true) then raise exception 'Only project admins can change roles'; end if;
  select role into v_old from public.project_members where project_id = p_project and user_id = p_user for update;
  if v_old is null then raise exception 'Not a member of this project'; end if;
  if v_old = 'admin' and p_role <> 'admin' and (select count(*) from public.project_members where project_id = p_project and role = 'admin') <= 1 then
    raise exception 'A project must keep at least one admin';
  end if;
  update public.project_members set role = p_role where project_id = p_project and user_id = p_user;
  select org_id into v_org from public.projects where id = p_project;
  perform public.log_event(v_org, 'project.member_role_changed', 'project_member', p_user, jsonb_build_object('project', p_project, 'from', v_old, 'to', p_role));
end $$;

create or replace function public.remove_project_member(p_project uuid, p_user uuid) returns void language plpgsql security definer set search_path = '' as $$
declare v_old public.project_role; v_org uuid; v_uid uuid := (select auth.uid());
begin
  if p_user <> v_uid and coalesce(private.project_role(p_project) <> 'admin', true) then raise exception 'Only project admins can remove members'; end if;
  select role into v_old from public.project_members where project_id = p_project and user_id = p_user for update;
  if v_old is null then raise exception 'Not a member of this project'; end if;
  if v_old = 'admin' and (select count(*) from public.project_members where project_id = p_project and role = 'admin') <= 1 then
    raise exception 'A project must keep at least one admin';
  end if;
  delete from public.project_members where project_id = p_project and user_id = p_user;
  select org_id into v_org from public.projects where id = p_project;
  perform public.log_event(v_org, 'project.member_removed', 'project_member', p_user, jsonb_build_object('project', p_project, 'role', v_old));
end $$;

-- caller's projects with their effective role (one query for the UI)
create or replace function public.my_projects() returns table (id uuid, org_id uuid, org_name text, name text, description text, created_at timestamptz, role public.project_role)
language sql stable security definer set search_path = '' as $$
  select p.id, p.org_id, o.name, p.name, p.description, p.created_at, private.project_role(p.id)
  from public.projects p join public.organisations o on o.id = p.org_id
  where private.can_view_project(p.id)
  order by p.created_at desc;
$$;

create or replace function public.project_member_list(p_project uuid) returns table (user_id uuid, display_name text, email text, role public.project_role, source text)
language sql stable security definer set search_path = '' as $$
  select pm.user_id, pr.display_name, pr.email, pm.role, 'project'::text
    from public.project_members pm join public.profiles pr on pr.id = pm.user_id
    where pm.project_id = p_project and private.can_view_project(p_project)
  union all
  select m.user_id, pr.display_name, pr.email,
         (case m.role when 'owner' then 'admin' when 'administrator' then 'admin' when 'project_manager' then 'admin'
            when 'designer' then 'designer' when 'student' then 'designer' when 'checker' then 'checker' when 'approver' then 'approver' else 'viewer' end)::public.project_role,
         'organisation'::text
    from public.projects p join public.memberships m on m.org_id = p.org_id join public.profiles pr on pr.id = m.user_id
    where p.id = p_project and private.can_view_project(p_project)
      and not exists (select 1 from public.project_members x where x.project_id = p_project and x.user_id = m.user_id);
$$;

-- ---------------------------------------------------------------- revision workflow on effective project roles
create or replace function public.check_revision(p_rev uuid, p_outcome text, p_comment text default '') returns void language plpgsql security definer set search_path = '' as $$
declare r public.revisions; v_org uuid; v_uid uuid := (select auth.uid()); v_new public.rev_status; v_role public.project_role;
begin
  select * into r from public.revisions where id = p_rev for update;
  if r.id is null then raise exception 'Revision not found'; end if;
  v_org := private.project_org(r.project_id);
  v_role := private.project_role(r.project_id);
  if v_role is null or v_role not in ('checker', 'admin') then raise exception 'Only a checker (or project admin) can check a revision'; end if;
  if r.created_by = v_uid then raise exception 'You cannot check a revision you created'; end if;
  if not private.mfa_ok(v_org) then raise exception 'Two-factor authentication required: verify your authenticator code, then try again'; end if;
  if r.status not in ('submitted','checked') then raise exception 'This revision is not awaiting checking'; end if;
  if p_outcome not in ('comment','recommend_approval','request_changes','reject') then raise exception 'Unknown outcome'; end if;
  if p_outcome in ('request_changes','reject') and btrim(coalesce(p_comment, '')) = '' then raise exception 'A comment is required'; end if;
  v_new := case p_outcome when 'recommend_approval' then 'checked' when 'request_changes' then 'changes_requested' when 'reject' then 'rejected' else r.status end;
  insert into public.reviews (revision_id, reviewer, kind, comment) values (p_rev, v_uid, p_outcome, coalesce(p_comment, ''));
  if v_new <> r.status then update public.revisions set status = v_new where id = p_rev; end if;
  perform public.log_event(v_org, 'revision.checked', 'revision', p_rev, jsonb_build_object('outcome', p_outcome, 'status', v_new));
end $$;

create or replace function public.approve_revision(p_rev uuid, p_approve boolean, p_comment text default '') returns void language plpgsql security definer set search_path = '' as $$
declare r public.revisions; v_org uuid; v_uid uuid := (select auth.uid()); v_checker uuid; v_role public.project_role;
begin
  select * into r from public.revisions where id = p_rev for update;
  if r.id is null then raise exception 'Revision not found'; end if;
  v_org := private.project_org(r.project_id);
  v_role := private.project_role(r.project_id);
  if v_role is null or v_role <> 'approver' then raise exception 'Only an approver can approve or reject a checked revision'; end if;
  if r.status <> 'checked' then raise exception 'The revision must be checked before approval'; end if;
  if not private.mfa_ok(v_org) then raise exception 'Two-factor authentication required: verify your authenticator code, then try again'; end if;
  if r.created_by = v_uid then raise exception 'You cannot approve a revision you created'; end if;
  select reviewer into v_checker from public.reviews where revision_id = p_rev and kind = 'recommend_approval' order by created_at desc limit 1;
  if v_checker = v_uid then raise exception 'The approver must be a different person from the checker'; end if;
  if not p_approve and btrim(coalesce(p_comment, '')) = '' then raise exception 'A comment is required to reject'; end if;
  insert into public.reviews (revision_id, reviewer, kind, comment) values (p_rev, v_uid, case when p_approve then 'approve' else 'reject' end, coalesce(p_comment, ''));
  update public.revisions set status = case when p_approve then 'approved'::public.rev_status else 'rejected'::public.rev_status end where id = p_rev;
  perform public.log_event(v_org, case when p_approve then 'revision.approved' else 'revision.rejected' end, 'revision', p_rev, jsonb_build_object('number', r.number, 'hash', r.content_hash));
end $$;

-- ---------------------------------------------------------------- developer console
create or replace function public.my_account() returns table (id uuid, email text, display_name text, account_tier text) language sql stable security definer set search_path = '' as $$
  select id, email, display_name, account_tier from public.profiles where id = (select auth.uid());
$$;

create or replace function public.dev_list_users(p_query text default '') returns table (id uuid, email text, display_name text, account_tier text, created_at timestamptz, projects bigint)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not private.is_developer() then raise exception 'Developer account required'; end if;
  return query
    select pr.id, pr.email, pr.display_name, pr.account_tier, pr.created_at,
           (select count(*) from public.project_members pm where pm.user_id = pr.id)
    from public.profiles pr
    where coalesce(p_query, '') = '' or pr.email ilike '%' || p_query || '%' or pr.display_name ilike '%' || p_query || '%'
    order by pr.account_tier, pr.created_at desc
    limit 200;
end $$;

create or replace function public.set_account_tier(p_user uuid, p_tier text) returns void language plpgsql security definer set search_path = '' as $$
declare v_old text;
begin
  if not private.is_developer() then raise exception 'Only a developer can change account tiers'; end if;
  if p_tier not in ('developer', 'user') then raise exception 'Unknown account tier'; end if;
  select account_tier into v_old from public.profiles where id = p_user for update;
  if v_old is null then raise exception 'User not found'; end if;
  if v_old = 'developer' and p_tier = 'user' and (select count(*) from public.profiles where account_tier = 'developer') <= 1 then
    raise exception 'At least one developer account must remain';
  end if;
  update public.profiles set account_tier = p_tier where id = p_user;
  insert into public.platform_events (actor, action, target, detail) values ((select auth.uid()), 'account.tier_changed', p_user, jsonb_build_object('from', v_old, 'to', p_tier));
end $$;

-- platform-level audit trail (tier changes, cache invalidation) — append-only, developers read
create table if not exists public.platform_events (
  id bigint generated always as identity primary key,
  actor uuid references auth.users(id) on delete set null,
  action text not null,
  target uuid,
  detail jsonb not null default '{}'::jsonb,
  created_at timestamptz not null default now()
);
alter table public.platform_events enable row level security;
revoke all on public.platform_events from anon, authenticated;
grant select on public.platform_events to authenticated;
drop policy if exists platform_events_select on public.platform_events;
create policy platform_events_select on public.platform_events for select to authenticated using (private.is_developer());

create or replace function public.dev_invalidate_cache_fact(p_fact_id text) returns integer language plpgsql security definer set search_path = '' as $$
declare v_n integer;
begin
  if not private.is_developer() then raise exception 'Developer account required'; end if;
  v_n := public.invalidate_cache_by_fact(p_fact_id);
  insert into public.platform_events (actor, action, detail) values ((select auth.uid()), 'cache.invalidated', jsonb_build_object('fact', p_fact_id, 'removed', v_n));
  return v_n;
end $$;

create or replace function public.dev_cache_stats() returns table (entries bigint, hits bigint, oldest timestamptz, newest timestamptz) language plpgsql stable security definer set search_path = '' as $$
begin
  if not private.is_developer() then raise exception 'Developer account required'; end if;
  return query select count(*), coalesce(sum(hit_count), 0)::bigint, min(last_used_at), max(last_used_at) from public.response_cache;
end $$;

-- ---------------------------------------------------------------- sign-up attempts (rate limit for the signup Edge Function)
create table if not exists public.signup_attempts (
  id bigint generated always as identity primary key,
  ip_hash text not null,
  created_at timestamptz not null default now()
);
create index if not exists signup_attempts_ip_idx on public.signup_attempts (ip_hash, created_at);
alter table public.signup_attempts enable row level security;
revoke all on public.signup_attempts from anon, authenticated;

-- ---------------------------------------------------------------- grants
revoke execute on function
  public.create_project(uuid, text, text), public.add_project_member(uuid, text, public.project_role),
  public.set_project_member_role(uuid, uuid, public.project_role), public.remove_project_member(uuid, uuid),
  public.my_projects(), public.project_member_list(uuid), public.check_revision(uuid, text, text),
  public.approve_revision(uuid, boolean, text), public.my_account(), public.dev_list_users(text),
  public.set_account_tier(uuid, text), public.dev_invalidate_cache_fact(text), public.dev_cache_stats()
from public, anon;
grant execute on function
  public.create_project(uuid, text, text), public.add_project_member(uuid, text, public.project_role),
  public.set_project_member_role(uuid, uuid, public.project_role), public.remove_project_member(uuid, uuid),
  public.my_projects(), public.project_member_list(uuid), public.check_revision(uuid, text, text),
  public.approve_revision(uuid, boolean, text), public.my_account(), public.dev_list_users(text),
  public.set_account_tier(uuid, text), public.dev_invalidate_cache_fact(text), public.dev_cache_stats()
to authenticated;

-- existing projects: creators become project admins so project-level management works for them too
insert into public.project_members (project_id, user_id, role, added_by)
select p.id, p.created_by, 'admin', p.created_by from public.projects p
on conflict (project_id, user_id) do nothing;
