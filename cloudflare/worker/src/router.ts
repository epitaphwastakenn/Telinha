import { Env, User } from "./lib";

export interface Call {
  request: Request;
  env: Env;
  url: URL;
}

export interface UserCall extends Call {
  user: User;
}

type Handler<C> = (call: C, ...params: string[]) => Response | Promise<Response>;

interface Route<C> {
  pattern: RegExp;
  handler: Handler<C>;
}

export class Router<C extends Call> {
  private routes = new Map<string, Route<C>[]>();

  on(method: string, path: string, handler: Handler<C>) {
    const pattern = new RegExp(`^${path.replace(/:[a-z]+/g, "([^/]+)")}$`);
    const list = this.routes.get(method) ?? [];
    list.push({ pattern, handler });
    this.routes.set(method, list);
    return this;
  }

  find(method: string, path: string): ((call: C) => Response | Promise<Response>) | null {
    for (const { pattern, handler } of this.routes.get(method) ?? []) {
      const found = path.match(pattern);
      if (found) return call => handler(call, ...found.slice(1));
    }
    return null;
  }
}
