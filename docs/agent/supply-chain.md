# Supply-chain rule

Written by Merlin, 2026-12-16 (task rl-04). Applies to everyone who installs or changes dependencies in
this repo: Vashira, Tim, Mao, Merlin, and CI.

Agent-Tale is a public repo that installs hundreds of packages written by strangers. The risk is a
compromised package version: it runs code on our machines at install time, or ships inside the site.
These rules make that hard, and keep it visible when it is attempted.

## The rules

1. **Wait 7 days.** No version younger than 7 days is installed. Most compromised releases are caught and
   pulled within days. "Update to latest" means the newest version that is at least 7 days old.
2. **Dependencies don't run scripts.** A dependency may run an install or build script only if it is on the
   allowlist. Today that list is `esbuild` and `sharp`.
3. **The lockfile is the truth.** `pnpm-lock.yaml` is committed. CI installs with `--frozen-lockfile`, so a
   build never picks a version nobody reviewed.
4. **A lockfile change is a code change.** It goes through a pull request, and the description says which
   packages moved and why. When a task says "no major bumps", that covers direct dependencies; an indirect
   major comes with its parent and is allowed, still covered by the 7-day rule and the install-script block.
5. **Adding a new dependency is a decision.** Ask first (Vashira or Merlin). Say what it is for, who
   maintains it, and what the alternative is. Prefer what the platform or an existing dependency already does.
6. **No drive-by execution.** Don't run `npx`, `pnpm dlx` or `curl | sh` for a package or script that is not
   already a dependency of this repo, unless Vashira asked for it.
7. **Registry only.** Dependencies come from the npm registry — not git URLs or tarball links.
8. **CI is pinned.** Every GitHub Action is pinned to a full commit SHA, not a tag. Workflows for pull
   requests get no secrets.

## How the rules are enforced

pnpm is pinned to 11.x through `packageManager` in `package.json` (task rl-05). A different local pnpm
switches to the pinned one by itself. The settings live in `pnpm-workspace.yaml` (task rl-06):

```yaml
minimumReleaseAge: 10080        # minutes = 7 days
allowBuilds:                    # the only packages that may run build scripts
  esbuild: true
  sharp: true
trustPolicy: no-downgrade       # refuse a version published with weaker trust evidence than earlier ones
trustPolicyExclude:             # exact versions only — see Exceptions
  - semver@6.3.1
blockExoticSubdeps: true        # no git or tarball sources for transitive dependencies
```

How pnpm 11 applies them (checked against pnpm.io/settings for pnpm 11.29.0):

- **The committed lockfile is checked too.** Every install verifies each entry already in `pnpm-lock.yaml`
  against `minimumReleaseAge` and `trustPolicy`, not only newly resolved versions. A policy can therefore
  fail an install even when no dependency changed.
- **The cooldown is strict.** Because `minimumReleaseAge` is set explicitly, `minimumReleaseAgeStrict` is on:
  when no version in the requested range is old enough, the install fails instead of falling back to a
  younger version.
- **Some safeguards are already pnpm 11 defaults.** `blockExoticSubdeps: true` is the default; it is written
  out so the rule stays visible. `strictDepBuilds: true` is also the default: a package with a build script
  that is not in `allowBuilds` fails the install with `ERR_PNPM_IGNORED_BUILDS`, rather than being skipped
  with a warning.
- **Names and places changed in pnpm 11.** `onlyBuiltDependencies`, `neverBuiltDependencies` and
  `ignoredBuiltDependencies` were removed; use `allowBuilds`. pnpm no longer reads its own settings from
  `.npmrc` (only registry and auth settings) or from the `pnpm` field in `package.json`; they belong in
  `pnpm-workspace.yaml`.

When pnpm moves to a new major, check the setting names against pnpm.io/settings again and report any that
don't apply.

Elsewhere:

- CI (rl-07): `pnpm install --frozen-lockfile`, build, test, `pnpm audit`.
- Releases (rust-08a, D31): `.github/workflows/release.yml` runs by hand only, from `main`. It is under
  the same rules as the pull-request workflow: every action pinned to a full commit SHA (rule 8) at a
  version at least 7 days old when pinned (rule 1), all from `actions/`, and no secrets but the job's own
  token. The job that compiles can only read; the job that can write compiles nothing.
- GitHub (rl-08, rl-09): Dependabot alerts and security updates on; `main` protected, CI required.
- Railway builds with `pnpm install --ignore-scripts` today; keep that or the allowlist, never neither.

## Exceptions

- **An urgent security fix younger than 7 days.** Allowed for that exact version only, through
  `minimumReleaseAgeExclude` (for example `astro@7.5.3`), approved by Vashira, with the advisory linked in
  the pull request. Remove the exclusion once the version is 7 days old.
- **A new package that needs a build script.** Ask first. If approved, add that one package to
  `allowBuilds` in the same pull request.
- **A trust-policy exclusion.** When `trustPolicy` rejects a version (`ERR_PNPM_TRUST_DOWNGRADE`), stop and
  report it with the evidence: who published it, and which earlier version had stronger trust evidence.
  If Vashira approves, add that exact version (for example `vite@6.4.1`) to `trustPolicyExclude`, with the
  reason in the pull request. Nothing broader: no package name without a version, no
  `trustPolicyIgnoreAfter` (Vashira, rl-06). Remove the entry once nothing depends on that version.

## If something looks wrong

An unexpected install script, a package that suddenly wants network or file access, a lockfile change
nobody asked for, a maintainer change on a small package: **stop, don't install, and tell Vashira.**
Being wrong costs a few minutes. Being right matters a lot.
