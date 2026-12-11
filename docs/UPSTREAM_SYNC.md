# Upstream Sync Strategy — OpenU60 International

This fork (`https://github.com/Pietr/openu60`) stays closely aligned with upstream (`https://github.com/Yakultt-t/openu60`) so upstream bug fixes, modem improvements, and new features can be merged continuously without losing localization or fork-specific features.

## 1. Git Remotes

Configure your local repository so pushing to upstream is impossible by accident:

```sh
git remote -v
# origin    https://github.com/Pietr/openu60.git (fetch/push)
# upstream  https://github.com/Yakultt-t/openu60.git (fetch)
```

Verify/enforce push lock on `upstream`:

```sh
git remote set-url --push upstream no_push
git remote -v
```

## 2. Branching Model

| Branch | Purpose | Who writes to it |
|---|---|---|
| `main` | Stable production branch of **OpenU60 International**; base for fork releases (`intl-v*`) | PRs / verified commits only |
| `sync/upstream-main` | Unmodified mirror tracking `upstream/main` | Automated sync workflow / `git merge --ff-only upstream/main` |
| `sync/upstream-<shortsha>` | Ephemeral merge PR branch created by GitHub Actions | `upstream-sync.yml` |
| `feat/*`, `l10n/*`, `fix/*` | Feature work, new translations, bug fixes | Fork contributors -> PR to `main` |

## 3. Automated Upstream Sync (`upstream-sync.yml`)

The workflow [`.github/workflows/upstream-sync.yml`](../.github/workflows/upstream-sync.yml) runs on a schedule (twice weekly) and via manual `workflow_dispatch`:

1. Fetches `upstream/main` cleanly and fast-forwards `sync/upstream-main`.
2. Checks whether `upstream/main` contains commits not yet merged into `main`.
3. Attempts a test merge on a dedicated branch (`sync/upstream-<sha>`):
   - **No conflicts**: pushes the PR branch, runs CI (`check_i18n.py`, `web-admin` build, Rust checks), and opens a detailed Pull Request against `main`.
   - **Merge conflicts**: leaves conflict markers untouched **OR** opens a conflict-alert report/issue summarizing conflicting files, upstream commit log, and whether `locales/` or UI files need translation updates. **It never force-overwrites fork localization files and never auto-merges.**

Every sync PR summary reports:
- New upstream commits & tags since last sync.
- List of modified upstream files.
- Whether conflicts exist and which files need manual resolution.
- Reminder to update `locales/{agent,screen,web-admin,installer}/{en-US,pl-PL,zh-CN}.json` for any newly added upstream UI strings.

## 4. Manual Sync & Conflict Resolution Playbook

When reviewing a sync PR or syncing locally:

```sh
# 1. Update upstream mirror branch
git fetch upstream
git switch sync/upstream-main
git merge --ff-only upstream/main

# 2. Create a working integration branch off main
git switch -c sync/manual-$(date +%Y%m%d) main

# 3. Merge upstream changes without auto-committing
git merge --no-commit upstream/main
```

### Resolving Conflicts Safely

- **If `locales/*` or `i18n` files conflict**: keep fork translation structure; inspect newly introduced Chinese strings in upstream (`git diff HEAD...upstream/main -- web-admin/ screen/ zte-agent/`) and add matching keys to `en-US.json`, `pl-PL.json`, and `zh-CN.json`.
- **If `web-admin/src/pages/*.tsx` or `screen/src/pages/*.rs` conflict**: take upstream's functional/API changes (new fields, endpoints, controls) and replace any newly added raw Chinese literals with `t('...')` / `crate::i18n::t(...)` calls.
- **If `zte-agent/src/update.rs` conflicts**: preserve upstream signature/verification improvements while retaining the `"intl"` fork channel logic (`resolve_fork_manifest`).

After resolving conflicts:

```sh
# Validate translations and builds
python3 scripts/ci/check_i18n.py
(cd web-admin && npm ci && npm run build)
cargo test --workspace
(cd desktop/openu60-installer && cargo test)

# Commit and open PR / merge into main
git commit -m "chore(sync): merge upstream <sha> into main"
```
