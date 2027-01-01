# 0027. Tenancy: one brand per deployment, built for many

- Status: Accepted
- Date: 2026-12-18

## Context

[ADR 0004](0004-whitelabel-instances.md) left the tenancy model open, and overview decision 4 said
every record carries a tenant ID. [instances.md section 2](../design/instances.md#2-tenancy)
chooses the model: version 1 runs one brand per deployment, designed so a later version can serve
several branded communities from one deployment ("hosted communities") without moving data.

Today the tenant is only a column default on `rooms` (`tenant = 'main'`), and nothing reads it.
Accounts, spaces and the safety tables are about to arrive ([ADR 0026](0026-accounts-and-sign-in.md),
[ADR 0028](0028-instances-own-safety-rules.md)). Scoping them is cheap now and expensive once there
are dozens of queries.

Tenancy and spaces are different things. A **tenant** is a brand: its own address, identity,
accounts and operator settings. A **space** is a community inside a brand
([ADR 0017](0017-scope-chain.md)). Most communities need a space, not a tenant.

## Decision

- **Version 1 serves one tenant per deployment.** Its id comes from the instance file
  (`[instance] tenant`, default `main`), so the rooms already stored keep working.
- **A tenant id is a short, stable name** (lowercase letters, digits and dashes), held in a
  `TenantId` newtype in the server. It never appears in a URL or on screen.
- **Every table carries `tenant`, and every primary key and reference includes it.** A row in one
  tenant can't refer to a row in another, because the database refuses the reference. This is the
  one guarantee that costs nothing now and would mean rewriting every table later.
- **Every query is scoped by the code's types.** Data access goes through functions that take a
  `TenantId`, and the tenant comes from the request (in version 1, from the configuration), never
  from anything a client sends. A query without the tenant in its `WHERE` clause fails a test that
  reads the SQL.
- **Every Valkey key starts with the tenant** (`t:{tenant}:…`), and so does every queue and channel
  name. Every log span carries the tenant as a field.
- **Configuration is looked up per tenant,** through a map with one entry, even now. Code asks for
  "this tenant's settings", never for "the settings".
- **Accounts belong to one tenant.** The same email address can have separate accounts on two
  tenants, as on two instances (instances.md section 1).
- **Two tenants run side by side in tests** from the first table that needs it: every repository
  function is checked to see only its own tenant's rows, and the Valkey and log checks do the same.
- **Postgres row-level security is on from day one,** as a second guard behind the types, so the
  guard is in place and tested before a second tenant exists.
  - Every table with tenant data has `FORCE ROW LEVEL SECURITY` and one policy: a row is seen and
    written only when its `tenant` equals the transaction's `hushfire.tenant` setting.
  - Every query runs in a transaction that first sets that with `set_config(..., true)`, which
    lasts only for the transaction, so a pooled connection never carries one tenant's setting
    into another's request. One helper opens these transactions, and it takes a `TenantId`.
  - With no tenant set, the setting reads as empty and a query sees no rows, so a forgotten setting
    fails closed.
  - The server connects as a role that owns nothing and can't bypass the policies. Migrations run
    as a separate owner role. The Compose file and the operator guide set up both.
- **Who answers in law for a hosted community** is decided before hosted communities are built,
  in its own ADR. Until then the deployment's operator answers for everything.

## Consequences

- Every new table and query does a little more work, and its review checks for the tenant.
- Every new table ships with its row-level security policy in the same migration. A test lists
  the tables and fails on any tenant table without one, and another runs a query with no tenant set
  and expects nothing back.
- Reads that used to be a single statement now run in a short transaction. The load test on each
  pull request will show if that costs anything that matters.
- Valkey has no such guard, so its keys rely on the prefix and the two-tenant tests alone.
- Hosted communities later need routing by address, per-tenant branding in the app and per-tenant
  operator roles, but no data moves and the database guard already exists.
- The existing `rooms` table gets `tenant` into its key, and `room_people`, `room_games` and
  `room_batches` gain the column and their policies, in one migration with the first account
  tables. The room code moves to the transaction helper at the same time.
- Tenant ids are internal, so renaming a brand never touches them.

## Alternatives considered

- **Row-level security once a second tenant exists.** Less work now, since with one tenant the
  guard can't catch anything. But adding it later means moving every query into transactions at
  once, and the guard would arrive untested just when it starts to matter.
- **A schema per tenant.** Strong separation, but every migration runs once per tenant, and
  connection pools multiply.
- **A database per tenant.** The strongest separation, and the costliest to run, against the cost
  targets (instances.md section 8).
- **No tenant column until hosted communities.** Cheapest today, and a rewrite of every table and
  query later. Decision 4 already ruled it out.
- **The tenant as a random UUID.** Globally unique, but tenants are few and named by operators,
  and a readable name makes logs and keys easier to work with.
