import { bootstrap, login, logout, recover, register, renewRecoveryCode } from "./auth";
import { createChannel, createRole, deleteChannel, deleteRole, setMemberRoles, updateChannel, updateRole } from "./channels";
import { deleteMessage, editMessage, listMessages, react, sendMessage, typing } from "./chat";
import { acceptRequest, listFriends, removeFriend, sendRequest } from "./friends";
import { searchGifs } from "./gifs";
import { acceptInvite, cleanupRealtime, createGroup, createInvite, deleteGroup, getGroup, groupIcon, listGroups, live, removeMember, renameGroup, setGroupIcon, updateMember } from "./groups";
import { getImage } from "./images";
import { currentUser, Env, error, json, Refusal } from "./lib";
import { invitePage, meta } from "./meta";
import { appearance, avatar, banner, me, removeBanner, saveAppearance, setAvatar, setBanner, updateProfile } from "./profile";
import { activate, camera, closeTracks, newSession, publish, ready, renegotiate, subscribe, subscribeAudio, subscribeCamera, usage } from "./realtime";
import { Call, Router, UserCall } from "./router";
export { Room } from "./room";
export { Usage } from "./usage";

const open = new Router<Call>()
  .on("GET", "/health", () => json({ ok: true }))
  .on("GET", "/v1/meta", async ({ env }) => json(await meta(env)))
  .on("GET", "/i/[A-Za-z0-9_-]{1,64}", ({ url }) => invitePage(url))
  .on("POST", "/v1/auth/bootstrap", bootstrap)
  .on("POST", "/v1/auth/register", register)
  .on("POST", "/v1/auth/login", login)
  .on("POST", "/v1/auth/recover", recover);

const signed = new Router<UserCall>()
  .on("POST", "/v1/me/recovery-code", renewRecoveryCode)
  .on("POST", "/v1/auth/logout", logout)
  .on("GET", "/v1/me", me)
  .on("GET", "/v1/me/appearance", appearance)
  .on("PATCH", "/v1/me/appearance", saveAppearance)
  .on("PATCH", "/v1/me", updateProfile)
  .on("PUT", "/v1/me/avatar", setAvatar)
  .on("PUT", "/v1/me/banner", setBanner)
  .on("DELETE", "/v1/me/banner", removeBanner)
  .on("GET", "/v1/banners/:user/\\d+", banner)
  .on("GET", "/v1/avatars/:user/\\d+", avatar)
  .on("GET", "/v1/groups", listGroups)
  .on("POST", "/v1/groups", createGroup)
  .on("GET", "/v1/usage", usage)
  .on("GET", "/v1/friends", listFriends)
  .on("GET", "/v1/gifs", searchGifs)
  .on("POST", "/v1/friends", sendRequest)
  .on("POST", "/v1/friends/:user/accept", acceptRequest)
  .on("DELETE", "/v1/friends/:user", removeFriend)
  .on("GET", "/v1/groups/:group", getGroup)
  .on("DELETE", "/v1/groups/:group", deleteGroup)
  .on("PATCH", "/v1/groups/:group", renameGroup)
  .on("POST", "/v1/groups/:group/channels", createChannel)
  .on("PATCH", "/v1/groups/:group/channels/:channel", updateChannel)
  .on("DELETE", "/v1/groups/:group/channels/:channel", deleteChannel)
  .on("POST", "/v1/groups/:group/roles", createRole)
  .on("PATCH", "/v1/groups/:group/roles/:role", updateRole)
  .on("DELETE", "/v1/groups/:group/roles/:role", deleteRole)
  .on("PUT", "/v1/groups/:group/members/:user/roles", setMemberRoles)
  .on("PUT", "/v1/groups/:group/icon(?:/\\d+)?", setGroupIcon)
  .on("GET", "/v1/groups/:group/icon(?:/\\d+)?", groupIcon)
  .on("POST", "/v1/groups/:group/invites", createInvite)
  .on("POST", "/v1/invites/:invite/accept", acceptInvite)
  .on("PATCH", "/v1/groups/:group/members/:user", updateMember)
  .on("DELETE", "/v1/groups/:group/members/:user", removeMember)
  .on("GET", "/v1/groups/:group/live", live)
  .on("POST", "/v1/groups/:group/realtime/session", newSession)
  .on("POST", "/v1/groups/:group/realtime/cleanup", cleanupRealtime)
  .on("POST", "/v1/groups/:group/realtime/publish", publish)
  .on("POST", "/v1/groups/:group/realtime/ready", ready)
  .on("POST", "/v1/groups/:group/realtime/activate", activate)
  .on("POST", "/v1/groups/:group/realtime/subscribe", subscribe)
  .on("POST", "/v1/groups/:group/realtime/subscribe/audio", subscribeAudio)
  .on("POST", "/v1/groups/:group/realtime/subscribe/camera", subscribeCamera)
  .on("POST", "/v1/groups/:group/realtime/camera", camera)
  .on("PUT", "/v1/groups/:group/realtime/renegotiate", renegotiate)
  .on("DELETE", "/v1/groups/:group/realtime/sessions/:session/tracks", closeTracks);

type ChatHandler = (call: UserCall, group: string, channel: string | null, ...rest: string[]) => Response | Promise<Response>;

// Chat of a text channel (…/channels/:channel/…), or of a private conversation.
// Without a channel, a group's chat is its first text channel (apps before 0.6.3).
function chat(method: string, path: string, handler: ChatHandler) {
  signed.on(method, `/v1/groups/:group${path}`, (call, group, ...rest) => handler(call, group, null, ...rest));
  signed.on(method, `/v1/groups/:group/channels/:channel${path}`, handler);
}

chat("GET", "/messages", listMessages);
chat("POST", "/messages", sendMessage);
chat("PATCH", "/messages/:message", (call, group, channel, id) => editMessage(call, group, id, channel));
chat("DELETE", "/messages/:message", (call, group, channel, id) => deleteMessage(call, group, id, channel));
chat("POST", "/messages/:message/reactions", (call, group, channel, id) => react(call, group, id, channel));
chat("GET", "/images/([0-9a-f-]{36})", (call, group, _, id) => getImage(call, group, id));
chat("POST", "/typing", typing);

async function handle(request: Request, env: Env): Promise<Response> {
  const url = new URL(request.url);
  const call = { request, env, url };
  const free = open.find(request.method, url.pathname);
  if (free) return free(call);
  const user = await currentUser(request, env);
  if (!user) return error("sessão inválida", 401);
  const route = signed.find(request.method, url.pathname);
  return route ? route({ ...call, user }) : error("rota não encontrada", 404);
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    try {
      return await handle(request, env);
    } catch (cause) {
      if (cause instanceof Refusal) return error(cause.message, cause.status);
      const message = cause instanceof Error ? cause.message : String(cause);
      console.error(message);
      return error("erro interno", 500);
    }
  },
};
