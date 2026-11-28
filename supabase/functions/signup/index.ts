// Account creation without email verification.
//
// Why an Edge Function instead of supabase.auth.signUp(): on the free tier, GoTrue sends a confirmation email for
// every sign-up and the project quickly hits the email rate limit. Creating the user server-side with the admin API
// and `email_confirm: true` sends no email at all, so sign-up never fails for rate-limit reasons. The client then
// signs in with the password it just chose. Abuse is limited per IP (hashed) in public.signup_attempts.
import { createClient } from "npm:@supabase/supabase-js@2";

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Headers": "authorization, x-client-info, apikey, content-type",
  "Access-Control-Allow-Methods": "POST, OPTIONS",
};
const json = (b: unknown, status = 200) => new Response(JSON.stringify(b), { status, headers: { ...CORS, "Content-Type": "application/json" } });

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/;
const MAX_PER_HOUR = 5;

async function sha256(s: string): Promise<string> {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
  return Array.from(new Uint8Array(d)).map((b) => b.toString(16).padStart(2, "0")).join("");
}

Deno.serve(async (req) => {
  if (req.method === "OPTIONS") return new Response("ok", { headers: CORS });
  if (req.method !== "POST") return json({ error: "Method not allowed" }, 405);
  try {
    let body: { email?: unknown; password?: unknown; display_name?: unknown };
    try { body = await req.json(); } catch { return json({ error: "Invalid request" }, 400); }
    const email = String(body.email ?? "").trim().toLowerCase();
    const password = String(body.password ?? "");
    const name = String(body.display_name ?? "").trim().slice(0, 80);
    if (!EMAIL.test(email) || email.length > 254) return json({ error: "Enter a valid email address." }, 400);
    if (password.length < 8 || password.length > 128) return json({ error: "The password must be 8 to 128 characters." }, 400);
    if (!/[A-Za-z]/.test(password) || !/[0-9]/.test(password)) return json({ error: "Use at least one letter and one number in the password." }, 400);
    if (name.length < 2) return json({ error: "Enter a display name (at least 2 characters). It is shown on reviews and approvals." }, 400);

    const admin = createClient(Deno.env.get("SUPABASE_URL")!, Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!, { auth: { persistSession: false } });

    const ip = (req.headers.get("x-forwarded-for") ?? "").split(",")[0].trim() || "unknown";
    const ipHash = await sha256(`strucal-signup|${ip}`);
    const since = new Date(Date.now() - 3600_000).toISOString();
    const { count } = await admin.from("signup_attempts").select("id", { count: "exact", head: true }).eq("ip_hash", ipHash).gte("created_at", since);
    if ((count ?? 0) >= MAX_PER_HOUR) return json({ error: "Too many accounts created from this network in the last hour. Try again later." }, 429);
    await admin.from("signup_attempts").insert({ ip_hash: ipHash });
    // keep the table small
    await admin.from("signup_attempts").delete().lt("created_at", new Date(Date.now() - 86400_000).toISOString());

    const { error } = await admin.auth.admin.createUser({ email, password, email_confirm: true, user_metadata: { display_name: name } });
    if (error) {
      const m = error.message.toLowerCase();
      if (m.includes("already") || m.includes("registered") || m.includes("exists")) return json({ error: "An account with this email already exists. Sign in instead." }, 409);
      if (m.includes("password")) return json({ error: "The password was rejected. Choose a stronger password." }, 400);
      console.error("signup failure", error.message);
      return json({ error: "The account could not be created. Try again shortly." }, 500);
    }
    return json({ ok: true });
  } catch (e) {
    console.error("signup exception", e instanceof Error ? e.message : String(e));
    return json({ error: "The account could not be created. Try again shortly." }, 500);
  }
});
