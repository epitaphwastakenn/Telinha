import { Env } from "./lib";

interface Active { group_id: string; session_id?: string; mids?: string[]; at?: number }

const settleMs = 120_000;

export class Usage implements DurableObject {
  private cached?: { bytes: number; until: number };
  private failed = false;

  constructor(private state: DurableObjectState, private env: Env) {}

  private month() { return new Date().toISOString().slice(0, 7); }

  private metered() {
    return !!(this.env.CF_ANALYTICS_TOKEN && this.env.CF_ACCOUNT_ID);
  }

  private async total() {
    if (!this.metered()) return 0;
    if (this.cached && this.cached.until > Date.now()) return this.cached.bytes;
    const now = new Date();
    const start = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 1));
    const query = `query Usage($account: String!, $start: Time!, $end: Time!) {
      viewer { accounts(filter: { accountTag: $account }) {
        callsUsageAdaptiveGroups(
          filter: { datetimeMinute_gt: $start, datetimeMinute_lt: $end }
          limit: 1
        ) { sum { egressBytes } }
      } }
    }`;
    const response = await fetch("https://api.cloudflare.com/client/v4/graphql", {
      method: "POST",
      headers: { authorization: `Bearer ${this.env.CF_ANALYTICS_TOKEN}`, "content-type": "application/json" },
      body: JSON.stringify({ query, variables: { account: this.env.CF_ACCOUNT_ID, start: start.toISOString(), end: now.toISOString() } }),
    });
    const result = await response.json<{ data: { viewer: { accounts: { callsUsageAdaptiveGroups: { sum: { egressBytes: number } }[] }[] } }; errors: unknown[] | null }>();
    if (!response.ok || result.errors) {
      console.error(`Cloudflare analytics: ${response.status}`);
      this.failed = true;
      return this.cached?.bytes ?? 0;
    }
    this.failed = false;
    const bytes = result.data.viewer.accounts[0]?.callsUsageAdaptiveGroups[0]?.sum.egressBytes ?? 0;
    this.cached = { bytes, until: Date.now() + 300_000 };
    return bytes;
  }

  async fetch(request: Request): Promise<Response> {
    const path = new URL(request.url).pathname;
    if (path === "/status") {
      const bytes = await this.total();
      return Response.json({ month: this.month(), reserved_bytes: bytes, warning: bytes >= 800_000_000_000, blocked: bytes >= 900_000_000_000, metered: this.metered() && !this.failed });
    }
    const input = await request.json<{ id: string; group_id: string; bitrate_bps?: number; session_id?: string; mids?: string[] }>();
    const active = await this.state.storage.get<Record<string, Active>>("active") ?? {};
    if (path === "/start") {
      active[input.id] = { group_id: input.group_id, at: Date.now() };
      await this.state.storage.put("active", active);
      await this.state.storage.setAlarm(Date.now() + 60_000);
    } else if (path === "/bind") {
      const entry = active[input.id];
      if (entry) {
        entry.session_id = input.session_id;
        entry.mids = input.mids;
        await this.state.storage.put("active", active);
      }
    } else if (path === "/stop") {
      delete active[input.id];
      await this.state.storage.put("active", active);
    }
    return Response.json({ reserved_bytes: 0 });
  }

  async alarm() {
    const rows = await this.env.DB.prepare("SELECT id FROM realtime_subscriptions").all<{ id: string }>();
    const valid = new Set(rows.results.map(row => row.id));
    const now = Date.now();
    const seen = await this.state.storage.get<Record<string, Active>>("active") ?? {};
    const gone = Object.entries(seen).filter(([id, entry]) => !valid.has(id) && now - (entry.at ?? 0) >= settleMs);
    for (const [, entry] of gone) if (entry.session_id && entry.mids?.length) await fetch(
      `https://rtc.live.cloudflare.com/v1/apps/${this.env.REALTIME_APP_ID}/sessions/${entry.session_id}/tracks/close`, {
        method: "PUT", headers: { authorization: `Bearer ${this.env.REALTIME_APP_SECRET}`, "content-type": "application/json" },
        body: JSON.stringify({ tracks: entry.mids.map(mid => ({ mid })), force: true }),
      });
    const active = await this.state.storage.get<Record<string, Active>>("active") ?? {};
    for (const [id] of gone) delete active[id];
    await this.state.storage.put("active", active);
    if (Object.keys(active).length) await this.state.storage.setAlarm(Date.now() + 60_000);
  }
}
