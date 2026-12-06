# Commit message rules

Conventional Commits 1.0 (https://www.conventionalcommits.org/) with project-specific scopes. Enforced by `.githooks/commit-msg` (pure bash — no commitizen). `scripts/release.sh` derives version bumps from types. Wire the hooks in every clone: `git config core.hooksPath .githooks` — history shows non-conforming subjects land precisely from machines where this was skipped.

## Format

```
<type>[(<scope>)][!]: <subject>

[optional body]

[optional footer]
```

### Type (required)

`feat`, `fix`, `perf`, `refactor`, `docs`, `style`, `test`, `build`, `ci`, `chore`, `revert`

### Scope (recommended, optional)

One of: `rust`, `vmangos`, `dashboard`, `discord-bot`, `scripts`, `db`, `bots`, `docs`.

- `rust` — the Rust game server (`vmangos-rs/`). The default for server work now that Rust is production.
- `bots` — bot AI specifically (`mangos-bots`, bot hosting in `mangosd`). When in doubt, `rust` is fine.
- `vmangos` — the deprecated C++ tree. Rare: oracle-only touches (comments, build fixes), never features.
- `dashboard` — Flask dashboard; `discord-bot` — Discord bot; `scripts` — `scripts/` and `vmangos-rs/scripts/`; `db` — SQL schema; `docs` — `docs/`, `AGENTS.md`, `.agents/rules/*`, `README.md`.

### Subject (required)

- Imperative mood (`add`, `fix`, `remove`), lowercase first letter, no trailing period, max 72 characters.
- Concrete: `fix priest shield not casting on warrior below 15%` beats `fix priest shield bug`.

### Body / footer (optional)

- Body explains **why**, wrap at 72. Keep commits tracker-agnostic: no Linear IDs (`JEF-123`), issue numbers, or project codes in subject, body, or footer — explain what is being fixed in plain words. Tracker linkage lives in Linear itself (and the coordinator's handoff notes), not in git history.
- `BREAKING CHANGE: <description>` + `!` when a change breaks an API shape, packet, schema, or config key. In `development` phase breaking changes are allowed, but they are still *marked* so resets and consumer updates aren't surprises.
- No `Co-Authored-By:` trailers by default.

## Version bumps (`scripts/release.sh`)

- `fix` → patch, `feat` → minor, everything else → no bump. The script accepts only `[patch|minor] [--dry-run]`; there is no major-bump path (edit the script deliberately if a major is ever wanted).
- The script tags, pushes, creates a GitHub Release, and posts to Discord #patch-notes via `discord-bot/post_patch_notes.py`. Latest tag: v0.9.0.

## One logical change per commit

```
feat(bots): add rogue stealth opener behavior
fix(bots): exclude warrior tank from PW:S above 15% HP
docs: document stealth opener in ARCHITECTURE.md
```

Three commits, three possible reverts, three changelog lines. Schema changes and their `mangos-db` census bump are one logical change — same commit.

## Examples

Good:

```
feat(rust): add WNL achievement deeds round trip

Implements the achievement deeds family against the hook design doc.
Points-only; waived criterion kinds excluded.
```

```
fix(db): pin characters census to 20 after dual-spec tables
```

Bad: `fixed bot bug` (no type, past tense), `feat: stuff` (non-concrete), `WIP`, `update` (all rejected by the hook).

## When the hook rejects you

Auto-subjects (`Merge ...`, `Revert ...`, `fixup! ...`, `squash! ...`, `amend! ...`) bypass. `git commit --amend` re-runs the hook. Don't reach for `--no-verify`: malformed subjects break release derivation, and the gitleaks scan in `pre-commit` exists for your protection. If the hook isn't firing at all, your clone is missing `git config core.hooksPath .githooks`.

## Who commits

Child/sub agents never commit or push; the coordinating parent reviews diffs, batches commits, and updates Linear (see `AGENTS.md` § Tracking and coordination).
