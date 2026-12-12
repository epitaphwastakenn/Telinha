/** Server errors read "message (HTTP 404)"; show just the message, capitalized. */
export function friendly(error: string): string {
  if (/^https?:\/\//i.test(error.trim()) || /connection|dns|timed? ?out|network/i.test(error)) return 'Sem conexão com o servidor.';
  const cut = error.lastIndexOf(' (HTTP ');
  const text = (cut >= 0 ? error.slice(0, cut) : error).trim();
  return text ? text[0].toUpperCase() + text.slice(1) + '.' : 'Algo deu errado.';
}
