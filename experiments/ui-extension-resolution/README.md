# Plugin-owned UI slot resolution fixture

Run `node --test experiments/ui-extension-resolution/resolve.test.mjs` with the
repository's Node version. Separately loaded manifests define the extension
point and its contribution; the resolver has no app-specific slot names. It
rejects ambiguous ownership, differing versions/schema identities, inactive
packages, denied per-call access and wrong-tenant contributions. Its only
renderer returns plain badge data, never plugin HTML, JavaScript or tokens.

The fixture's registry, actor, resource references and policy callback are
trusted test inputs. Matching declared schema identities is not validation of
a payload. Production must validate the declared context contract, derive the
owner and active package generation from signed admissions, and use actual
server IAM, zones and resource authorization. This test does not wire a real
UI slot, prove permission isolation of the current Worker bridge, or imply
that the present Projects UI can remove its hardcoded mount today.
