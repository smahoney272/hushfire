# Instance configuration fixtures

The server (Rust) and the web app (TypeScript) both read the instance file. These fixtures keep
them reading it the same way. The Rust types in `src/config/` are the definition; both test
suites check themselves against these files:

- `*.toml` beside a `*.public.json`: the file must load, and its public part must equal the JSON,
  which is also what `GET /api/instance` serves. `example` is `deploy/instance.example.toml`.
- `invalid/*.toml`: both sides must refuse the file.
- `copy/invalid/*.ftl`: both sides must refuse an instance's own words written like this. The words
  they must take are `deploy/copy.example.ftl`.
- `complete.toml` sets every theme token an instance may change, so a token added on one side
  only fails the other side's tests.

Every file here holds a `[server]` section because the server needs one. The web app ignores
`[server]` and `[database]`.
