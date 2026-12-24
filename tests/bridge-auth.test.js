import { test } from "node:test";
import assert from "node:assert/strict";
import { generateKeyPair, SignJWT } from "jose";
import { oauth } from "../scripts/bridge-auth.mjs";
test("OAuth restringe emissor, usuário, público, validade e permissão", async () => {
  const { publicKey, privateKey } = await generateKeyPair("ES256");
  const issuer = "https://issuer.example",
    resource = "https://studio.example/mcp";
  const env = {
    IMHOTEP_RESOURCE: resource,
    IMHOTEP_ISSUER: issuer,
    IMHOTEP_SUBJECT: "authorized",
    IMHOTEP_JWKS: issuer + "/keys",
  };
  assert.throws(() => oauth({ ...env, IMHOTEP_SUBJECT: "" }));
  const provider = oauth(env, async () => publicKey);
  const auth = async (claims) =>
    provider.authorize(
      "Bearer " +
        (await new SignJWT({
          sub: "authorized",
          aud: resource,
          iss: issuer,
          scope: "imhotep:read",
          exp: Math.floor(Date.now() / 1000) + 120,
          ...claims,
        })
          .setProtectedHeader({ alg: "ES256" })
          .sign(privateKey)),
    );
  assert.deepEqual(await auth({}), { write: false });
  assert.deepEqual(await auth({ scope: "imhotep:read imhotep:write" }), {
    write: true,
  });
  for (const bad of [
    { iss: "wrong" },
    { sub: "another" },
    { aud: "other" },
    { scope: "imhotep:write" },
    { exp: 1 },
  ])
    assert.equal(await auth(bad), null);
});
