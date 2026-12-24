// Resource server only. The configured identity provider handles login and consent.
import { createRemoteJWKSet, jwtVerify } from "jose";
function https(value) {
  const url = new URL(value);
  if (
    url.protocol !== "https:" ||
    url.username ||
    url.password ||
    url.hash ||
    url.search
  )
    throw Error("Endereço HTTPS inválido");
  return url;
}
export function oauth(env, keys) {
  const {
    IMHOTEP_RESOURCE: resource,
    IMHOTEP_ISSUER: issuer,
    IMHOTEP_SUBJECT: subject,
    IMHOTEP_JWKS: jwks,
  } = env;
  if (!resource && !issuer && !subject && !jwks) return null;
  if (!subject || !issuer || !resource || !jwks)
    throw Error("Configuração OAuth incompleta");
  const endpoint = https(resource);
  if (endpoint.pathname !== "/mcp")
    throw Error("O recurso deve terminar em /mcp");
  https(issuer);
  const source = keys ?? createRemoteJWKSet(https(jwks));
  const metadata =
    endpoint.origin + "/.well-known/oauth-protected-resource/mcp";
  return {
    metadata,
    info: {
      resource,
      authorization_servers: [issuer],
      bearer_methods_supported: ["header"],
      scopes_supported: ["imhotep:read", "imhotep:write"],
    },
    async authorize(header) {
      if (!header?.startsWith("Bearer ")) return null;
      try {
        const { payload } = await jwtVerify(header.slice(7), source, {
          issuer,
          audience: resource,
          subject,
          algorithms: ["RS256", "ES256"],
          requiredClaims: ["exp", "sub", "scope"],
        });
        const scopes =
          typeof payload.scope === "string" ? payload.scope.split(" ") : [];
        if (!scopes.includes("imhotep:read")) return null;
        return { write: scopes.includes("imhotep:write") };
      } catch {
        return null;
      }
    },
  };
}
