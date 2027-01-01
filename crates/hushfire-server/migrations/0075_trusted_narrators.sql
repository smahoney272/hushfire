-- A space can say that it trusts someone to run its games (docs/adr/0129-new-accounts-and-trusted-narrators.md).
ALTER TABLE scope_roles DROP CONSTRAINT scope_roles_role_check;
ALTER TABLE scope_roles ADD CONSTRAINT scope_roles_role_check
    CHECK (role IN ('owner', 'admin', 'moderator', 'trusted-narrator', 'narrator'));
ALTER TABLE role_names DROP CONSTRAINT role_names_role_check;
ALTER TABLE role_names ADD CONSTRAINT role_names_role_check
    CHECK (role IN ('owner', 'admin', 'moderator', 'trusted-narrator', 'narrator'));
